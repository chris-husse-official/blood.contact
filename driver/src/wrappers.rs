//! One `extern "C"` function per exposed function, and one per object type that drops it:
//!
//! ```text
//! __blood_<crate>__<Owner>__<name>(out: *mut u64, <slots>, <arguments>) -> u8   // 0 ok, 1 Err, 2 panicked
//! __blood_<crate>__<Owner>__drop(object: *mut T) -> u8
//! __blood_<crate>__0take_<T>(parts: *const u64, dst: *mut T) -> u8     // 64 bits each for usize and isize
//! ```
//!
//! Each object in the result has a slot, in the order of the type; it is written only if the result holds
//! the object. `&str` and slices are a pointer and a `u64` length, plain values a pointer to their words
//! (see [`crate::encode`]), objects the address of their storage. An object passed by value is moved out
//! of its storage whatever the status is. A `Copy` type that is not plain crosses like an object, but it is
//! copied, not moved, and nothing drops it.
//!
//! A `String` or `Vec<T>` in the result belongs to the caller, as a pointer, a length and a capacity. It passes
//! these three words, unchanged and once, to the `0take` function of the element type, which copies the
//! elements to `dst` and frees the buffer. There is one such function for each element type in use.
//!
//! The caller must not pass the address of one object as `&mut T` and, in the same call, a second time in
//! any way: Rust relies on `&mut` being the only access. The wrappers cannot check that. Blood does, because
//! it lends the storage of a `&mut` parameter as `mut`. The same holds for a `&mut` slice.
//!
//! The call itself stands outside `unsafe`, so rustc checks that it is a safe one.

use crate::encode::{checked, decode, encode};
use crate::subset::{Crate, Function, Object, Shape, Take};
use std::fmt::Write;

const PRELUDE: &str = r#"
    // Named here so that the wrappers do not depend on the edition or the prelude of the crate.
    extern crate std as rt;

    fn guard(call: impl rt::ops::FnOnce() -> u8) -> u8 {
        match rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(call)) {
            rt::result::Result::Ok(status) => status,
            rt::result::Result::Err(payload) => {
                // A payload can panic when it is dropped, and so can the payload of that panic.
                let dropped = rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(|| rt::mem::drop(payload)));
                if let rt::result::Result::Err(second) = dropped {
                    rt::mem::forget(second);
                }
                2
            }
        }
    }

    /// An empty slice may come with any pointer, null included.
    unsafe fn slice<'a, T>(start: *const T, len: usize) -> &'a [T] {
        if len == 0 { &[] } else { unsafe { rt::slice::from_raw_parts(start, len) } }
    }

    unsafe fn slice_mut<'a, T>(start: *mut T, len: usize) -> &'a mut [T] {
        if len == 0 { &mut [] } else { unsafe { rt::slice::from_raw_parts_mut(start, len) } }
    }

    /// The buffer belongs to Blood from here on.
    unsafe fn hand_over<T>(out: *mut u64, buffer: rt::vec::Vec<T>) {
        let (start, len, capacity) = buffer.into_raw_parts();
        unsafe {
            *out = start as usize as u64;
            *out.add(1) = len as u64;
            *out.add(2) = capacity as u64;
        }
    }

    /// The buffer that [`hand_over`] gave away.
    unsafe fn taken<T>(parts: *const u64) -> rt::vec::Vec<T> {
        unsafe {
            let (start, len, capacity) = (*parts, *parts.add(1), *parts.add(2));
            rt::vec::Vec::from_raw_parts(start as usize as *mut T, len as usize, capacity as usize)
        }
    }

    /// `dst` may be anything if there is nothing to copy.
    unsafe fn take<T: rt::marker::Copy>(parts: *const u64, dst: *mut T) -> u8 {
        unsafe {
            let buffer = taken::<T>(parts);
            if !buffer.is_empty() {
                rt::ptr::copy_nonoverlapping(buffer.as_ptr(), dst, buffer.len());
            }
        }
        0
    }

    /// For the integers whose size depends on the target. Blood has only those of a fixed size.
    unsafe fn take_widened<T: rt::marker::Copy, U>(parts: *const u64, dst: *mut U, widen: fn(T) -> U) -> u8 {
        unsafe {
            for (i, element) in taken::<T>(parts).into_iter().enumerate() {
                dst.add(i).write(widen(element));
            }
        }
        0
    }

    fn hash_of<T: rt::hash::Hash>(value: &T) -> u64 {
        let mut hasher = rt::hash::DefaultHasher::new();
        value.hash(&mut hasher);
        rt::hash::Hasher::finish(&hasher)
    }

    fn text_of<E>(error: E, print: impl rt::ops::FnOnce(&E) -> rt::string::String) -> rt::string::String {
        let text = print(&error);
        // Here and not at the end of the function: if this panics, the text is freed.
        rt::mem::drop(error);
        text
    }
"#;

/// The source of the module that holds all wrappers.
pub fn module(krate: &Crate) -> String {
    let mut source = format!("mod __blood_wrappers {{{PRELUDE}");
    for shape in &krate.types {
        if let Shape::Object(object) = shape {
            source += &drop_wrapper(object).unwrap_or_default();
        }
    }
    for Take { element, symbol } in &krate.takes {
        let (in_blood, take) = match *element {
            "usize" => ("u64", "take_widened(parts, dst, |x: usize| x as u64)"),
            "isize" => ("i64", "take_widened(parts, dst, |x: isize| x as i64)"),
            element => (element, "take(parts, dst)"),
        };
        let _ = write!(
            source,
            "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {symbol}(parts: *const u64, dst: *mut {in_blood}) -> u8 {{
        unsafe {{ {take} }}
    }}
"
        );
    }
    for f in &krate.functions {
        source += &wrapper(f, &f.symbol, argument);
        if let Some(symbol) = &f.lent_symbol {
            source +=
                &wrapper(f, symbol, |i, shape| if i == 0 { lent_self(shape) } else { argument(i, shape) });
        }
    }
    source + "}\n"
}

fn drop_wrapper(Object { path, drop_symbol, .. }: &Object) -> Option<String> {
    let drop_symbol = drop_symbol.as_ref()?;
    Some(format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {drop_symbol}(object: *mut {path}) -> u8 {{
        guard(|| {{ unsafe {{ rt::ptr::drop_in_place(object) }}; 0 }})
    }}
"
    ))
}

/// How one parameter arrives, and what the wrapper does with it.
struct Argument {
    /// The C parameters.
    declared: String,
    /// Turns them into the variable `a<i>`.
    prepared: String,
    /// The argument of the call.
    passed: String,
    /// The preparation takes the object out of its storage.
    moves: bool,
}

fn argument(i: usize, shape: &Shape) -> Argument {
    let a = format!("a{i}");
    let new = |declared: String, prepared: String| Argument {
        declared,
        prepared: format!("let {a} = unsafe {{ {prepared} }};"),
        passed: a.clone(),
        moves: false,
    };
    if let Some(some) = shape.optional() {
        let Argument { declared, prepared, moves, .. } = argument(i, some);
        return Argument {
            declared: format!("{a}_some: bool, {declared}"),
            prepared: format!(
                "let {a} = if {a}_some {{ {prepared} rt::option::Option::Some({a}) }} \
                 else {{ rt::option::Option::None }};"
            ),
            passed: a,
            moves,
        };
    }
    let len = checked("usize", "u64", &format!("{a}_len"));
    match shape {
        Shape::Scalar("usize") => new(format!("{a}: u64"), checked("usize", "u64", &a)),
        Shape::Scalar("isize") => new(format!("{a}: i64"), checked("isize", "i64", &a)),
        Shape::Scalar(name) => new(format!("{a}: {name}"), a.clone()),
        // Blood's `str` is always UTF-8.
        Shape::Str => new(
            format!("{a}: *const u8, {a}_len: u64"),
            format!("rt::str::from_utf8_unchecked(slice({a}, {len}))"),
        ),
        Shape::Slice { mutable, element } => {
            let element = match &**element {
                Shape::Scalar(name) => name,
                Shape::Plain(plain) => plain.variants[0].path.as_str(),
                _ => unreachable!("refused as an element"),
            };
            let (pointer, make) = if *mutable { ("*mut", "slice_mut") } else { ("*const", "slice") };
            new(format!("{a}: {pointer} {element}, {a}_len: u64"), format!("{make}({a}, {len})"))
        }
        Shape::Plain(_) => new(format!("{a}: *const u64"), decode(shape, &a, 0)),
        Shape::String | Shape::Vec(_) | Shape::Message { .. } | Shape::Copied(_) => {
            unreachable!("refused as a parameter")
        }
        Shape::Object(object) => {
            Argument { moves: true, ..new(format!("{a}: *mut {}", object.path), format!("{a}.read()")) }
        }
        Shape::Ref { mutable, to } => match &**to {
            Shape::Object(object) if *mutable => {
                new(format!("{a}: *mut {}", object.path), format!("&mut *{a}"))
            }
            Shape::Object(object) => new(format!("{a}: *const {}", object.path), format!("&*{a}")),
            to => Argument { passed: format!("&{a}"), ..new(format!("{a}: *const u64"), decode(to, &a, 0)) },
        },
    }
}

/// `self` of a method on what Rust lent as `&mut`: a slot of Blood's that holds the address. Blood passes that as
/// `mut`, so its checker sees that the object changes.
fn lent_self(shape: &Shape) -> Argument {
    let Shape::Ref { mutable: true, to } = shape else { unreachable!("only a `&mut self` method has one") };
    let Shape::Object(object) = &**to else { unreachable!("only an object is lent as `&mut`") };
    Argument {
        declared: "a0: *mut u64".into(),
        prepared: format!("let a0 = unsafe {{ &mut *(a0.read() as usize as *mut {}) }};", object.path),
        passed: "a0".into(),
        moves: false,
    }
}

/// The wrapper `symbol` for the function, with its arguments as `argument` prepares them.
fn wrapper(function: &Function, symbol: &str, argument: impl Fn(usize, &Shape) -> Argument) -> String {
    let arguments: Vec<Argument> =
        function.parameters.iter().enumerate().map(|(i, (_, s))| argument(i, s)).collect();
    let mut declared = vec!["out: *mut u64".to_string()];
    let results = [Some(&function.result), function.error.as_ref()];
    let slots = results.into_iter().flatten().flat_map(objects);
    declared.extend(slots.enumerate().map(|(i, object)| format!("slot{i}: *mut {}", object.path)));
    declared.extend(arguments.iter().map(|a| a.declared.clone()));

    // Moves first: whichever way the wrapper returns, the caller's storage is then empty.
    let (moves, others): (Vec<_>, Vec<_>) = arguments.iter().partition(|a| a.moves);
    let mut body = String::new();
    for argument in moves.into_iter().chain(others) {
        let _ = writeln!(body, "            {}", argument.prepared);
    }
    let passed = arguments.iter().map(|a| a.passed.as_str()).collect::<Vec<_>>().join(", ");
    let _ = writeln!(body, "            let value = {}({passed});", function.path);

    let mut slots = 0;
    let mut store =
        |shape, status| format!("{{ unsafe {{ {}}} {status} }}", encode(shape, "value", 0, &mut slots));
    let result = store(&function.result, 0);
    let _ = match &function.error {
        None => writeln!(body, "            {result}"),
        Some(error) => writeln!(
            body,
            "            match value {{\n                rt::result::Result::Ok(value) => {result}\n                \
             rt::result::Result::Err(value) => {}\n            }}",
            store(error, 1)
        ),
    };
    format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {}({}) -> u8 {{
        guard(|| {{
{body}        }})
    }}
",
        symbol,
        declared.join(", ")
    )
}

/// The objects in a result, in the order in which [`encode`] numbers their slots.
fn objects(shape: &Shape) -> Vec<&Object> {
    match shape {
        Shape::Object(object) => vec![object],
        Shape::Copied(shape) => objects(shape),
        Shape::Plain(plain) => {
            plain.variants.iter().flat_map(|v| &v.fields).flat_map(|f| objects(&f.shape)).collect()
        }
        _ => Vec::new(),
    }
}
