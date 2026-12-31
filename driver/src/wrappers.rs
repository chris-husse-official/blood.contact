//! One `extern "C"` function per exposed function, and one per object type that drops it:
//!
//! ```text
//! __blood_<crate>__<Owner>__<name>(out: *mut u64, <slots>, <arguments>) -> Reply { status: u64, word: u64 }
//! __blood_<crate>__<Owner>__drop(object: *mut T) -> Reply
//! ```
//!
//! `status` is 0 for a result, 1 for the error of a `Result`, 2 for a panic. `word` is the first word of the
//! result or error (see [`crate::encode`]), or 0. A `Reply` comes back in two registers, so most results never
//! touch memory. The other words go to `out[1]` and on, each at its own index; `out[0]` is not written. `out` is
//! only a parameter if the result or the error has more than one word.
//!
//! Each object in the result has a slot, in the order of the type; it is written only if the result holds
//! the object. `&str` and slices are a pointer and a `u64` length, objects the address of their storage. A plain
//! value is its words, each a `u64` parameter, or a pointer to them if it has more than [`REGISTER_WORDS`]. An
//! object passed by value is moved out of its storage whatever the status is. A `Copy` type that is not plain
//! crosses like an object, but it is copied, not moved, and nothing drops it.
//!
//! A `String` or `Vec<T>` in the result belongs to the caller, as a pointer, a length and a capacity. The buffer
//! is a `malloc` block of `capacity` elements: the caller uses it as its own and frees it with `free`. There is
//! none if the capacity is 0. The elements of `Vec<usize>` and `Vec<isize>` have 64 bits on every target.
//!
//! The caller must not pass the address of one object as `&mut T` and, in the same call, a second time in
//! any way: Rust relies on `&mut` being the only access. The wrappers cannot check that. Blood does, because
//! it lends the storage of a `&mut` parameter as `mut`. The same holds for a `&mut` slice.
//!
//! The call itself stands outside `unsafe`, so rustc checks that it is a safe one.

use crate::encode::{checked, decode, encode, words};
use crate::subset::{Crate, Function, Object, Shape};
use std::fmt::Write;

const PRELUDE: &str = r#"
    // Named here so that the wrappers do not depend on the edition or the prelude of the crate.
    extern crate std as rt;

    #[repr(C)]
    pub struct Reply {
        status: u64,
        word: u64,
    }

    const PANICKED: Reply = Reply { status: 2, word: 0 };

    #[inline(always)]
    fn guard(call: impl rt::ops::FnOnce() -> Reply) -> Reply {
        match rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(call)) {
            rt::result::Result::Ok(reply) => reply,
            rt::result::Result::Err(payload) => panicked(payload),
        }
    }

    #[cold]
    #[inline(never)]
    fn panicked(payload: rt::boxed::Box<dyn rt::any::Any + rt::marker::Send>) -> Reply {
        // A payload can panic when it is dropped, and so can the payload of that panic.
        let dropped = rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(|| rt::mem::drop(payload)));
        if let rt::result::Result::Err(second) = dropped {
            rt::mem::forget(second);
        }
        PANICKED
    }

    /// An empty slice may come with any pointer, null included.
    unsafe fn slice<'a, T>(start: *const T, len: usize) -> &'a [T] {
        if len == 0 { &[] } else { unsafe { rt::slice::from_raw_parts(start, len) } }
    }

    unsafe fn slice_mut<'a, T>(start: *mut T, len: usize) -> &'a mut [T] {
        if len == 0 { &mut [] } else { unsafe { rt::slice::from_raw_parts_mut(start, len) } }
    }

    fn parts<T>(buffer: rt::vec::Vec<T>) -> [u64; 3] {
        let (start, len, capacity) = buffer.into_raw_parts();
        [start as usize as u64, len as u64, capacity as u64]
    }

    /// For the integers whose size depends on the target: the same buffer where they have 64 bits.
    fn widened<T, U>(buffer: rt::vec::Vec<T>, widen: impl rt::ops::Fn(T) -> U) -> rt::vec::Vec<U> {
        buffer.into_iter().map(widen).collect()
    }

    fn text_of<E>(error: E, print: impl rt::ops::FnOnce(&E) -> rt::string::String) -> rt::string::String {
        let text = print(&error);
        // Here and not at the end of the function: if this panics, the text is freed.
        rt::mem::drop(error);
        text
    }
"#;

/// The buffer belongs to Blood from here on. It is a block of `malloc`, because that is what Rust's own
/// allocator uses for elements of up to 8 bytes.
const HAND_OVER: &str = r#"
    use parts as hand_over;
"#;

/// The same if the crate, or one it depends on, has a `#[global_allocator]`: only that one can free its
/// blocks, so Blood gets a copy.
const HAND_OVER_A_COPY: &str = r#"
    fn hand_over<T: rt::marker::Copy>(buffer: rt::vec::Vec<T>) -> [u64; 3] {
        use rt::alloc::GlobalAlloc;
        if buffer.is_empty() {
            return parts(rt::vec::Vec::<T>::new());
        }
        let layout = rt::alloc::Layout::for_value(buffer.as_slice());
        unsafe {
            let copy = rt::alloc::System.alloc(layout).cast::<T>();
            if copy.is_null() {
                rt::alloc::handle_alloc_error(layout);
            }
            rt::ptr::copy_nonoverlapping(buffer.as_ptr(), copy, buffer.len());
            [copy as usize as u64, buffer.len() as u64, buffer.len() as u64]
        }
    }
"#;

/// A plain value of more words than this is passed as a pointer to them.
pub const REGISTER_WORDS: usize = 4;

/// The source of the module that holds all wrappers.
pub fn module(krate: &Crate) -> String {
    let hand_over = if krate.has_allocator { HAND_OVER_A_COPY } else { HAND_OVER };
    let mut source = format!("mod __blood_wrappers {{{PRELUDE}{hand_over}");
    for shape in &krate.types {
        if let Shape::Object(object) = shape {
            source += &drop_wrapper(object).unwrap_or_default();
        }
    }
    krate.functions.iter().for_each(|f| source += &wrapper(f));
    source + "}\n"
}

fn drop_wrapper(Object { path, drop_symbol, .. }: &Object) -> Option<String> {
    let drop_symbol = drop_symbol.as_ref()?;
    Some(format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {drop_symbol}(object: *mut {path}) -> Reply {{
        guard(|| {{ unsafe {{ rt::ptr::drop_in_place(object) }}; Reply {{ status: 0, word: 0 }} }})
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
        Shape::Plain(_) => {
            let (declared, prepared) = plain_argument(&a, shape);
            new(declared, prepared)
        }
        Shape::String | Shape::Vec(_) | Shape::Message { .. } => unreachable!("refused as a parameter"),
        Shape::Object(object) => {
            Argument { moves: true, ..new(format!("{a}: *mut {}", object.path), format!("{a}.read()")) }
        }
        Shape::Ref { mutable, to } => match &**to {
            Shape::Object(object) if *mutable => {
                new(format!("{a}: *mut {}", object.path), format!("&mut *{a}"))
            }
            Shape::Object(object) => new(format!("{a}: *const {}", object.path), format!("&*{a}")),
            to => {
                let (declared, prepared) = plain_argument(&a, to);
                Argument { passed: format!("&{a}"), ..new(declared, prepared) }
            }
        },
    }
}

/// The C parameters for a plain value, and the expression that makes it from them.
fn plain_argument(a: &str, shape: &Shape) -> (String, String) {
    let count = words(shape);
    let decoded = decode(shape, "words", 0);
    if count > REGISTER_WORDS {
        return (format!("{a}: *const [u64; {count}]"), format!("let words = &*{a}; {decoded}"));
    }
    let names: Vec<_> = (0..count).map(|k| format!("{a}_{k}")).collect();
    let declared = names.iter().map(|name| format!("{name}: u64")).collect::<Vec<_>>().join(", ");
    (declared, format!("let words: [u64; {count}] = [{}]; {decoded}", names.join(", ")))
}

fn wrapper(function: &Function) -> String {
    let arguments: Vec<Argument> =
        function.parameters.iter().enumerate().map(|(i, (_, s))| argument(i, s)).collect();
    let results = || [Some(&function.result), function.error.as_ref()].into_iter().flatten();
    let mut declared = Vec::new();
    if results().any(|shape| words(shape) > 1) {
        declared.push("out: *mut u64".to_string());
    }
    let slots = results().flat_map(objects);
    declared.extend(slots.enumerate().map(|(i, object)| format!("slot{i}: *mut {}", object.path)));
    declared.extend(arguments.iter().map(|a| a.declared.clone()).filter(|d| !d.is_empty()));

    // Moves first: whichever way the wrapper returns, the caller's storage is then empty.
    let (moves, others): (Vec<_>, Vec<_>) = arguments.iter().partition(|a| a.moves);
    let mut body = String::new();
    for argument in moves.into_iter().chain(others) {
        let _ = writeln!(body, "            {}", argument.prepared);
    }
    let passed = arguments.iter().map(|a| a.passed.as_str()).collect::<Vec<_>>().join(", ");
    let _ = writeln!(body, "            let value = {}({passed});", function.path);

    let mut slots = 0;
    let mut store = |shape, status| {
        let stored = encode(shape, "value", 0, &mut slots);
        format!("{{ let mut word = 0; unsafe {{ {stored}}} Reply {{ status: {status}, word }} }}")
    };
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
    pub extern \"C\" fn {}({}) -> Reply {{
        guard(|| {{
{body}        }})
    }}
",
        function.symbol,
        declared.join(", ")
    )
}

/// The objects in a result, in the order in which [`encode`] numbers their slots.
fn objects(shape: &Shape) -> Vec<&Object> {
    match shape {
        Shape::Object(object) => vec![object],
        Shape::Plain(plain) => {
            plain.variants.iter().flat_map(|v| &v.fields).flat_map(|f| objects(&f.shape)).collect()
        }
        _ => Vec::new(),
    }
}
