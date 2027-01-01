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
//! object passed by value is moved out of its storage whatever the status is. A `Copy` type that is not plain has a
//! slot like an object, but nothing drops it, and as an argument, by value or as `&`, it is its bytes: as many `u64`
//! parameters as they fill, at least one, or the address of its storage if these are more than [`REGISTER_WORDS`].
//!
//! A `String` or `Vec<T>` in the result belongs to the caller, as a pointer, a length and a capacity. The buffer
//! is a `malloc` block of `capacity` elements: the caller uses it as its own and frees it with `free`. There is
//! none if the capacity is 0. The elements of `Vec<usize>` and `Vec<isize>` have 64 bits on every target.
//!
//! `String` and `Vec<scalar>` as parameters are a pointer and a length, too: the wrapper copies them. Data of any
//! other size crosses as a stream (see [`crate::parcel`]). If a result came in buffers of its own, its six words go
//! back to
//!
//! ```text
//! __blood_<crate>__0release(parts: *const u64) -> Reply
//! __blood_<crate>__0stack() -> Reply                      // where the stack ends; only for types that hold themselves
//! ```
//!
//! The caller must not pass the address of one object as `&mut T` and, in the same call, a second time in
//! any way: Rust relies on `&mut` being the only access. The wrappers cannot check that. Blood does, because
//! it lends the storage of a `&mut` parameter as `mut`. The same holds for a `&mut` slice.
//!
//! A function with type parameters that Blood gives has more in front: how many words the values for each
//! have, and for each type parameter of which it takes or reads a value the function of Blood that knows the type. See
//! [`crate::erased`].
//!
//! The call itself stands outside `unsafe`, so rustc checks that it is a safe one.

use crate::closures;
use crate::encode::{buffer, checked, decode, element, encode, words};
use crate::erased::{self, Parameter};
use crate::exact;
use crate::operations::operations;
use crate::parcel;
use crate::subset::{Crate, Function, Nested, Object, Shape, is_loose};
use std::fmt::Write;

const PRELUDE: &str = r#"
    // Named here so that the wrappers do not depend on the edition or the prelude of the crate.
    extern crate std as rt;

    /// Calls a closure of Rust's.
    macro_rules! called {
        ($closure:expr $(, $argument:expr)*) => { ($closure)($($argument),*) };
    }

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

    /// A list of its own for Rust, of numbers whose size may depend on the target.
    fn sized<T: rt::convert::TryFrom<U>, U: rt::marker::Copy>(list: &[U]) -> rt::vec::Vec<T> {
        let fits = |x: &U| match T::try_from(*x) {
            rt::result::Result::Ok(x) => x,
            rt::result::Result::Err(_) => rt::panic!("a number from Blood does not fit this target"),
        };
        rt::iter::Iterator::collect(rt::iter::Iterator::map(list.iter(), fits))
    }

    /// Blood counts nanoseconds in an `i64`, which are 292 years.
    fn nanoseconds(of: &rt::time::Duration) -> u64 {
        rt::cmp::Ord::min(of.as_nanos(), i64::MAX as u128) as u64
    }

    /// No time is left where Blood's is negative, as in `end - now`.
    fn duration(nanoseconds: u64) -> rt::time::Duration {
        rt::time::Duration::from_nanos(rt::cmp::Ord::max(nanoseconds as i64, 0) as u64)
    }

    /// A list of its own for Rust, from a block that Blood has given away. There is none for an empty list.
    unsafe fn given_list<T: rt::marker::Copy>(at: u64, len: u64) -> rt::vec::Vec<T> {
        if len == 0 {
            return rt::vec::Vec::new();
        }
        let list = unsafe { slice(at as usize as *const T, len as usize) }.to_vec();
        unsafe { end_block(at) };
        list
    }

    /// The same for numbers whose size may depend on the target.
    unsafe fn given_sized<T: rt::convert::TryFrom<U>, U: rt::marker::Copy>(at: u64, len: u64) -> rt::vec::Vec<T> {
        sized(&unsafe { given_list::<U>(at, len) })
    }

    /// Frees a block of `malloc` that Blood has given away.
    unsafe fn end_block(at: u64) {
        unsafe extern "C" {
            fn free(block: *mut rt::ffi::c_void);
        }
        unsafe { free(at as usize as *mut rt::ffi::c_void) }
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

/// The buffer belongs to Blood from here on.
const HAND_OVER: &str = r#"
    use self::parts as hand_over;
"#;

/// The same if Rust's buffers are no blocks of `malloc`: Blood gets a copy that is one.
const HAND_OVER_A_COPY: &str = r#"
    fn hand_over<T: rt::marker::Copy>(buffer: rt::vec::Vec<T>) -> [u64; 3] {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut rt::ffi::c_void;
        }
        if buffer.is_empty() {
            return parts(rt::vec::Vec::<T>::new());
        }
        let layout = rt::alloc::Layout::for_value(buffer.as_slice());
        unsafe {
            let copy = malloc(layout.size()).cast::<T>();
            if copy.is_null() {
                rt::alloc::handle_alloc_error(layout);
            }
            rt::ptr::copy_nonoverlapping(buffer.as_ptr(), copy, buffer.len());
            [copy as usize as u64, buffer.len() as u64, buffer.len() as u64]
        }
    }
"#;

/// On wasm both sides take blocks from one memory. Rust's own allocator there and Blood's would each believe that
/// all of it past some address is theirs, so Rust uses Blood's.
const ALLOCATOR: &str = r#"
    struct Malloc;

    #[global_allocator]
    static MALLOC: Malloc = Malloc;

    unsafe extern "C" {
        fn malloc(size: usize) -> *mut u8;
        fn calloc(count: usize, size: usize) -> *mut u8;
        fn realloc(block: *mut u8, size: usize) -> *mut u8;
        fn posix_memalign(block: *mut *mut u8, align: usize, size: usize) -> i32;
        fn free(block: *mut u8);
    }

    /// What `malloc` gives without being asked.
    const ALIGN: usize = 16;

    unsafe impl rt::alloc::GlobalAlloc for Malloc {
        unsafe fn alloc(&self, layout: rt::alloc::Layout) -> *mut u8 {
            if layout.align() <= ALIGN {
                return unsafe { malloc(layout.size()) };
            }
            let mut block = rt::ptr::null_mut();
            let status = unsafe { posix_memalign(&mut block, layout.align(), layout.size()) };
            if status == 0 { block } else { rt::ptr::null_mut() }
        }

        unsafe fn alloc_zeroed(&self, layout: rt::alloc::Layout) -> *mut u8 {
            if layout.align() <= ALIGN {
                return unsafe { calloc(1, layout.size()) };
            }
            let block = unsafe { self.alloc(layout) };
            if !block.is_null() {
                unsafe { block.write_bytes(0, layout.size()) };
            }
            block
        }

        unsafe fn realloc(&self, block: *mut u8, layout: rt::alloc::Layout, size: usize) -> *mut u8 {
            if layout.align() <= ALIGN {
                return unsafe { realloc(block, size) };
            }
            let new = unsafe { self.alloc(rt::alloc::Layout::from_size_align_unchecked(size, layout.align())) };
            if !new.is_null() {
                unsafe {
                    rt::ptr::copy_nonoverlapping(block, new, rt::cmp::Ord::min(layout.size(), size));
                    free(block);
                }
            }
            new
        }

        unsafe fn dealloc(&self, block: *mut u8, _: rt::alloc::Layout) {
            unsafe { free(block) }
        }
    }
"#;

/// Named so that no crate of the user's can be meant.
pub const SERDE: &str = "__blood_serde";

/// What the wrappers need of serde.
fn bridge(krate: &Crate) -> String {
    let mut source = format!(
        "\n    extern crate {SERDE} as serde;\n    mod serde_bridge {{\n{}\n    }}\n",
        include_str!("serde_bridge.rs")
    );
    if krate.keeps_serde_values() {
        source += &format!("    mod serde_any {{\n{}\n    }}\n", include_str!("serde_any.rs"));
    }
    source
}

/// For functions that take or give any value of Blood's: see `subset/values.rs`.
fn values(krate: &Crate) -> String {
    let [shape, describe] = value_symbols(krate);
    let text = "unsafe { rt::str::from_utf8_unchecked(slice(text, text_len as usize)) }";
    let known = "Reply { status: 0, word: serde_bridge::known(low, high) }";
    let id = ["low: u64", "high: u64"].map(String::from);
    let description =
        ["words: *const u64", "words_len: u64", "text: *const u8", "text_len: u64"].map(String::from);
    let described = format!(
        "            let words = unsafe {{ slice(words, words_len as usize) }};
            Reply {{ status: 0, word: serde_bridge::describe(low, high, words, {text}) }}\n"
    );
    extern_function(&shape, &id, &format!("            {known}\n"))
        + &extern_function(&describe, &[&id[..], &description].concat(), &described)
}

/// The wrappers that give the number of a type's description, and that take the description.
pub fn value_symbols(krate: &Crate) -> [String; 2] {
    ["shape", "describe"].map(|name| format!("__blood_{}__0{name}", krate.name))
}

/// A plain value or a `Copy` object of more words than this is passed as a pointer to them.
pub const REGISTER_WORDS: usize = 4;

/// The source of the module that holds all wrappers.
pub fn module(krate: &Crate) -> String {
    let hand_over = if krate.uses_malloc { HAND_OVER } else { HAND_OVER_A_COPY };
    let allocator = if krate.needs_allocator { ALLOCATOR } else { "" };
    let mut source = format!("mod __blood_wrappers {{{PRELUDE}{hand_over}{allocator}");
    if krate.is_generic() {
        source += &exact::source(&krate.exact, krate.keeps_serde_values());
    }
    for shape in &krate.types {
        if let Shape::Object(object) = shape {
            source += &drop_wrapper(object, krate).unwrap_or_default();
        }
    }
    if krate.uses_streams() {
        source += &parcel::module(&krate.data, &krate.foreign);
        let body = "            unsafe { stream::release(parts) }; Reply { status: 0, word: 0 }\n";
        source += &extern_function(&krate.release_symbol(), &["parts: *const u64".into()], body);
        if let Some(symbol) = krate.stack_symbol() {
            let body = "            Reply { status: 0, word: stream::stack_end() as u64 }\n";
            source += &extern_function(&symbol, &[], body);
        }
    }
    if krate.functions.iter().any(Function::takes_a_closure) {
        source += closures::PRELUDE;
    }
    for f in krate.functions.iter().chain(&krate.helpers) {
        source += &wrapper(f, &f.symbol, krate, argument);
        if let Some(symbol) = &f.lent_symbol {
            source += &wrapper(
                f,
                symbol,
                krate,
                |i, shape| {
                    if i == 0 { lent_self(shape) } else { argument(i, shape) }
                },
            );
        }
    }
    if krate.serde.is_some() || krate.keeps_serde_values() {
        source += &bridge(krate);
    }
    if krate.serde.is_some() {
        source += &values(krate);
    }
    source += &operations(krate);
    source + "}\n"
}

fn drop_wrapper(Object { path, drop_symbol, elements, size, align, .. }: &Object, krate: &Crate) -> Option<String> {
    let drop_symbol = drop_symbol.as_ref()?;
    let enter = entered(krate);
    if !elements.is_empty() {
        // The size is from the first run, which has another `Any`: see `erased.rs`.
        let mut body = format!(
            "            const {{ rt::assert!(rt::mem::size_of::<{path}>() <= {size} && rt::mem::align_of::<{path}>() <= {align}) }};\n"
        );
        // A value of this type can be dropped while a function runs that makes values of another one.
        for (p, _) in elements.iter().enumerate().filter(|(_, e)| e.is_made()) {
            let _ = writeln!(body, "            let _making{p} = crate::__blood_any::expect_none::<{p}>();");
        }
        body += &format!("            {enter}\n");
        body += "            unsafe { rt::ptr::drop_in_place(object) }; Reply { status: 0, word: 0 }\n";
        let declared = [format!("object: *mut {path}")];
        return Some(for_each_size(drop_symbol, elements, &krate.exact, &declared, &body));
    }
    Some(format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {drop_symbol}(object: *mut {path}) -> Reply {{
        guard(|| {{ {enter} unsafe {{ rt::ptr::drop_in_place(object) }}; Reply {{ status: 0, word: 0 }} }})
    }}
"
    ))
}

/// Runs the crate's function that gets the thread ready, if there is one.
fn entered(krate: &Crate) -> String {
    krate.enter.as_ref().map(|path| format!("{path}();")).unwrap_or_default()
}

/// How one parameter arrives, and what the wrapper does with it.
pub struct Argument {
    /// The C parameters.
    pub declared: String,
    /// Turns them into the variable `a<i>`.
    pub prepared: String,
    /// The argument of the call.
    pub passed: String,
    /// The preparation takes the object out of its storage.
    pub moves: bool,
}

pub fn argument(i: usize, shape: &Shape) -> Argument {
    let a = format!("a{i}");
    let new = |declared: String, prepared: String| Argument {
        declared,
        prepared: format!("let {a} = unsafe {{ {prepared} }};"),
        passed: a.clone(),
        moves: false,
    };
    if let Some(some) = shape.optional() {
        // The value itself has to outlive the `if` that makes it.
        let (some, passed) = match some {
            Shape::Ref { to, .. } if in_registers(to).is_some() => (&**to, format!("{a}.as_ref()")),
            Shape::Slice { element, .. } if element.holds_element() => (some, format!("{a}.as_deref()")),
            some => (some, a.clone()),
        };
        let Argument { declared, prepared, moves, .. } = argument(i, some);
        return Argument {
            declared: format!("{a}_some: bool, {declared}"),
            prepared: format!(
                "let {a} = if {a}_some {{ {prepared} rt::option::Option::Some({a}) }} \
                 else {{ rt::option::Option::None }};"
            ),
            passed,
            moves,
        };
    }
    if let (Shape::Object(object), Some(count)) = (shape, in_registers(shape)) {
        // Padding has no value, and a `u64` may not say that of itself.
        let names: Vec<_> = (0..count).map(|k| format!("{a}_{k}")).collect();
        let declared =
            names.iter().map(|name| format!("{name}: rt::mem::MaybeUninit<u64>")).collect::<Vec<_>>();
        let words = names.join(", ");
        let read = format!("let words = [{words}]; words.as_ptr().cast::<{}>().read_unaligned()", object.path);
        return new(declared.join(", "), read);
    }
    let len = checked("usize", "u64", &format!("{a}_len"));
    match shape {
        Shape::Scalar("usize") => new(format!("{a}: u64"), checked("usize", "u64", &a)),
        Shape::Scalar("isize") => new(format!("{a}: i64"), checked("isize", "i64", &a)),
        Shape::Scalar(name) if !is_loose(name) => new(format!("{a}: {name}"), a.clone()),
        // Blood's `str` is always UTF-8.
        Shape::Str => new(
            format!("{a}: *const u8, {a}_len: u64"),
            format!("rt::str::from_utf8_unchecked(slice({a}, {len}))"),
        ),
        Shape::Slice { mutable, element } if element.holds_element() => {
            let Shape::Element { number, .. } = **element else { unreachable!("refused as an element") };
            let (how, mutable, lent) =
                if *mutable { ("change_list", "mut ", "&mut *") } else { ("lend_list", "", "&*") };
            // Blood has an address as a number of 64 bits, on every target.
            let list = self::element(how, number, &format!("{a} as usize as *const u64, {len}"));
            Argument {
                prepared: format!("let {mutable}{a} = unsafe {{ {list} }};"),
                passed: format!("{lent}{a}"),
                ..new(format!("{a}: u64, {a}_len: u64"), String::new())
            }
        }
        Shape::Slice { mutable, element } => {
            let element = match &**element {
                Shape::Scalar(name) => name,
                Shape::Plain(plain) => plain.variants[0].path.as_str(),
                _ => unreachable!("refused as an element"),
            };
            let (pointer, make) = if *mutable { ("*mut", "slice_mut") } else { ("*const", "slice") };
            new(format!("{a}: {pointer} {element}, {a}_len: u64"), format!("{make}({a}, {len})"))
        }
        Shape::Plain(_) | Shape::Scalar(_) => {
            let (declared, prepared) = plain_argument(&a, shape);
            Argument { moves: shape.holds_element(), ..new(declared, prepared) }
        }
        Shape::String => new(
            format!("{a}: *const u8, {a}_len: u64"),
            format!("rt::string::String::from(rt::str::from_utf8_unchecked(slice({a}, {len})))"),
        ),
        Shape::Vec(element) => {
            let (in_blood, copy) = match *element {
                "usize" => ("u64", "sized::<usize, u64>"),
                "isize" => ("i64", "sized::<isize, i64>"),
                element => (element, "<[_]>::to_vec"),
            };
            new(format!("{a}: *const {in_blood}, {a}_len: u64"), format!("{copy}(slice({a}, {len}))"))
        }
        Shape::Nested(Nested { source, passed, .. }) => {
            let (value, passed) = parcel::argument(source, *passed, &a);
            let prepared = format!("let {a} = {value};");
            Argument { declared: String::new(), prepared, passed, moves: false }
        }
        Shape::Closure(closure) => closures::argument(&a, closure),
        Shape::Message { .. } | Shape::Copied(_) | Shape::Cow(_) | Shape::Definition(_) => {
            unreachable!("refused as a parameter")
        }
        Shape::Element { number, .. } => {
            Argument { moves: true, ..new(format!("{a}: *const u64"), element("take", *number, &a)) }
        }
        Shape::Rows(_) => {
            let (declared, prepared) = plain_argument(&a, shape);
            Argument { moves: true, ..new(declared, prepared) }
        }
        Shape::Values { number, .. } => {
            Argument { moves: true, ..new(format!("{a}: *const u64"), element("take_list", *number, &a)) }
        }
        Shape::Value { of, owned, list } => {
            let len = |of: &str| checked("usize", "u64", &format!("{a}_{of}_len"));
            let make = match (list, owned) {
                (false, false) => "lent",
                (false, true) => "owned",
                (true, false) => "all_lent",
                (true, true) => "all_owned",
            };
            new(
                format!("{a}_words: *const u64, {a}_words_len: u64, {a}_text: *const u8, {a}_text_len: u64"),
                format!(
                    "serde_bridge::Blood::<{of}>::{make}(t{of}, slice({a}_words, {}), \
                     rt::str::from_utf8_unchecked(slice({a}_text, {})))",
                    len("words"),
                    len("text")
                ),
            )
        }
        Shape::Object(object) => {
            Argument { moves: true, ..new(format!("{a}: *mut {}", object.path), format!("{a}.read()")) }
        }
        Shape::Ref { mutable: true, to } if matches!(**to, Shape::String | Shape::Vec(_)) => {
            let Argument { declared, prepared, .. } = argument(i, to);
            Argument {
                declared: format!("{declared}, {a}_out: *mut [u64; 3]"),
                // A future takes what it uses, and the list has to be here afterwards.
                prepared: prepared.replacen("let ", "let mut ", 1) + &format!(" let {a}_at = &mut {a};"),
                passed: format!("{a}_at"),
                moves: false,
            }
        }
        // Rust has the list, and Blood gets what Rust makes of it.
        Shape::Ref { mutable: true, to } if matches!(**to, Shape::Values { .. }) => {
            let Argument { prepared, .. } = argument(i, to);
            Argument {
                prepared: prepared.replacen("let ", &format!("let {a}_out = {a}; let mut "), 1)
                    // Nothing is left there if the call panics.
                    + &format!(" unsafe {{ {a}_out.cast::<[u64; 3]>().write([0; 3]) }}; let {a}_at = &mut {a};"),
                passed: format!("{a}_at"),
                moves: true,
                ..new(format!("{a}: *mut u64"), String::new())
            }
        }
        Shape::Ref { mutable, to } => match &**to {
            Shape::Object(object) if *mutable => {
                new(format!("{a}: *mut {}", object.path), format!("&mut *{a}"))
            }
            Shape::Object(object) if in_registers(to).is_none() => {
                new(format!("{a}: *const {}", object.path), format!("&*{a}"))
            }
            Shape::Object(_) => Argument { passed: format!("&{a}"), ..argument(i, to) },
            // The value stays Blood's: it is a copy of its bits that the function sees, and nobody drops that.
            Shape::Element { number, .. } => Argument {
                passed: format!("&*{a}"),
                ..new(format!("{a}: *const u64"), element("lent", *number, &a))
            },
            to if to.holds_element() => {
                let (declared, prepared) = plain_argument(&a, to);
                let prepared = format!("rt::mem::ManuallyDrop::new({{ {prepared} }})");
                Argument { passed: format!("&*{a}"), ..new(declared, prepared) }
            }
            Shape::Value { .. } => Argument { passed: format!("&{a}"), ..argument(i, to) },
            to => {
                let (declared, prepared) = plain_argument(&a, to);
                Argument { passed: format!("&{a}"), ..new(declared, prepared) }
            }
        },
    }
}

/// How many words a `Copy` object crosses as, if it is small enough.
pub fn in_registers(shape: &Shape) -> Option<usize> {
    let Shape::Object(Object { drop_symbol: None, size, .. }) = shape else { return None };
    let count = (*size as usize).div_ceil(8).max(1);
    (count <= REGISTER_WORDS).then_some(count)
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

/// The C parameters for a plain value, and the expression that makes it from them.
fn plain_argument(a: &str, shape: &Shape) -> (String, String) {
    let count = words(shape);
    let decoded = decode(shape, "words", 0);
    if count > REGISTER_WORDS || shape.holds_element() {
        return (format!("{a}: *const [u64; {count}]"), format!("let words = &*{a}; {decoded}"));
    }
    let names: Vec<_> = (0..count).map(|k| format!("{a}_{k}")).collect();
    let declared = names.iter().map(|name| format!("{name}: u64")).collect::<Vec<_>>().join(", ");
    (declared, format!("let words: [u64; {count}] = [{}]; {decoded}", names.join(", ")))
}

/// The variable `value` in the wrapper is the result of this.
pub fn call(function: &Function, arguments: &[Argument]) -> String {
    let mut all: Vec<String> = arguments.iter().map(|a| a.passed.clone()).collect();
    for (at, len) in function.arrays.iter().rev() {
        let array = format!("[{}]", all[*at..at + len].join(", "));
        all.splice(*at..at + len, [array]);
    }
    let mut passed = all.join(", ");
    if !function.through.is_empty() {
        passed = format!("{}({passed}", function.through).replacen(&arguments[0].passed, &format!("{})", arguments[0].passed), 1);
    }
    // Any other type parameter is an `impl Serialize`, which an argument gives.
    let named = function.generics.iter().enumerate().filter(|(_, value)| value.is_named);
    let types = named.map(|(of, _)| format!("serde_bridge::Blood<'_, {of}>")).collect::<Vec<_>>().join(", ");
    let types = if types.is_empty() { types } else { format!("::<{types}>") };
    let (before, after) = &function.around;
    format!("{before}{}{types}({passed}){after}", function.path)
}

/// The wrapper `symbol` for the function, with its arguments as `argument` prepares them.
fn wrapper(
    function: &Function,
    symbol: &str,
    krate: &Crate,
    argument: impl Fn(usize, &Shape) -> Argument,
) -> String {
    let arguments: Vec<Argument> =
        function.parameters.iter().enumerate().map(|(i, (_, s))| argument(i, s)).collect();
    let mut declared = declared_result(function);
    declared.extend(declared_arguments(function, &arguments));
    let mut call = call(function, &arguments);
    if let Some(awaited) = &function.awaited {
        // The call is a part of the future: it may need the runtime as well.
        call = format!("{}({})", awaited.block_on, future(function, &call));
    }
    let enter =
        if function.awaited.is_some() { String::new() } else { format!("            {}\n", entered(krate)) };
    let body = format!(
        "{}{enter}{}{}            let value = {call};\n{}{}",
        buffers(function),
        types(function),
        prepared(function, &arguments),
        given_back(function),
        stored(function)
    );
    if function.elements.is_empty() {
        extern_function(symbol, &declared, &body)
    } else {
        sized_function(symbol, function, krate, &declared, &body)
    }
}

/// The same function for each size that the values of its type parameters can have, with what knows their types.
pub fn sized_function(
    symbol: &str,
    function: &Function,
    krate: &Crate,
    declared: &[String],
    body: &str,
) -> String {
    let is_needed = |p: &usize| {
        function.elements[*p].is_made() || function.parameters.iter().any(|(_, shape)| takes(shape, *p))
    };
    let mut all: Vec<_> =
        (0..function.elements.len()).filter(is_needed).map(|p| format!("g{p}: u64")).collect();
    all.extend_from_slice(declared);
    for_each_size(symbol, &function.elements, &krate.exact, &all, body)
}

/// Whether a value for the type parameter number `p` stands in the parameter.
pub fn takes(shape: &Shape, p: usize) -> bool {
    match shape {
        Shape::Element { number, .. } | Shape::Values { number, .. } => *number == p,
        Shape::Ref { to, .. } | Shape::Slice { element: to, .. } | Shape::Rows(to) => takes(to, p),
        Shape::Closure(closure) => closure.answers().any(|answer| takes(&answer.shape, p)),
        Shape::Plain(plain) => plain.variants.iter().flat_map(|v| &v.fields).any(|f| takes(&f.shape, p)),
        _ => false,
    }
}

/// The same function for each size that a value of Blood can have: `V0`, `V1`, .. in the inner one are the types that
/// stand for the type parameters `elements`. `sizes` has a byte for each.
fn for_each_size(
    symbol: &str,
    elements: &[Parameter],
    exact: &[usize],
    declared: &[String],
    body: &str,
) -> String {
    let count = elements.len();
    let with = |text: &str, ty: &dyn Fn(usize) -> String| {
        (0..count).fold(text.to_string(), |text, p| text.replace(&erased::path(p), &ty(p)))
    };
    let declared = declared.join(", ");
    let outside = with(&declared, &|p| erased::path_of_size(erased::WORDS, p, &elements[p]));
    let inside = |text: &str| with(text, &|p| format!("V{p}"));
    let names: Vec<_> = (parameters(&declared).iter().filter_map(|p| p.split_once(": ")))
        .map(|(name, ty)| if inside(ty) == ty { name.to_string() } else { format!("{name}.cast()") })
        .collect();
    let names = names.join(", ");
    let mut arms = String::new();
    let is_exact: Vec<_> = elements.iter().map(|e| e.is_exact).collect();
    let all = erased::sizes(&is_exact, exact);
    for (i, sizes) in all.iter().enumerate() {
        let number = sizes.iter().rev().fold(0, |all, n| all << 8 | n);
        let pattern = if i + 1 == all.len() { "_".to_string() } else { number.to_string() };
        let list = sizes.iter().enumerate().map(|(p, size)| erased::path_of_size(*size, p, &elements[p]));
        let list = list.collect::<Vec<_>>().join(", ");
        writeln!(arms, "            {pattern} => sized::<{list}>({names}),").unwrap();
    }
    let copy = |e: &Parameter| if e.needs.contains("copy") { " + rt::marker::Copy" } else { "" };
    let types = elements.iter().enumerate().map(|(p, e)| format!("V{p}: Value{}", copy(e)));
    let types = types.collect::<Vec<_>>().join(", ");
    let (declared, body) = (inside(&declared), inside(body));
    format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {symbol}(sizes: u64, {outside}) -> Reply {{
        fn sized<{types}>({declared}) -> Reply {{
            guard(|| {{
{body}            }})
        }}
        match sizes {{
{arms}        }}
    }}
"
    )
}

/// The C parameters in a list of them, whose types can have commas, too. The type of a closure has an arrow.
fn parameters(declared: &str) -> Vec<&str> {
    let (mut found, mut depth, mut start) = (Vec::new(), 0, 0);
    for (i, c) in declared.char_indices() {
        match c {
            '>' if declared[..i].ends_with('-') => {}
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                found.push(declared[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    found.push(declared[start..].trim());
    found
}

/// The C parameters for the types that Blood fills in: the number of each one's description.
pub fn declared_types(function: &Function) -> Vec<String> {
    (0..function.generics.len()).map(|of| format!("t{of}: u64")).collect()
}

/// The statements that make the variable `t<of>` of each, and say which type the call is to read.
pub fn types(function: &Function) -> String {
    let mut body = String::new();
    for (of, value) in function.generics.iter().enumerate() {
        let _ = writeln!(body, "            let t{of} = unsafe {{ serde_bridge::shape(t{of}) }};");
        if value.read && function.awaited.is_none() {
            let _ = writeln!(body, "            let _expected{of} = serde_bridge::expect::<{of}>(t{of});");
        }
    }
    // A future of such a function runs on this thread: none that makes a value can be started.
    for (p, _) in function.elements.iter().enumerate().filter(|(_, e)| e.is_made()) {
        let words = format!("<{} as Value>::WORDS", erased::path(p));
        let _ = writeln!(
            body,
            "            let _making{p} = unsafe {{ crate::__blood_any::expect::<{p}>(g{p}, {words}) }};"
        );
    }
    body
}

/// The future of a call. It says which types it is to read each time it goes on: that may be on another thread.
pub fn future(function: &Function, call: &str) -> String {
    let read = function.generics.iter().enumerate().filter(|(_, value)| value.read);
    read.fold(format!("async move {{ {call}.await }}"), |future, (of, _)| {
        format!("serde_bridge::expecting::<{of}, _>(t{of}, {future})")
    })
}

pub fn extern_function(symbol: &str, declared: &[String], body: &str) -> String {
    format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {symbol}({}) -> Reply {{
        guard(|| {{
{body}        }})
    }}
",
        declared.join(", ")
    )
}

/// The C parameters for the types that Blood gives and for the arguments. A unit has none, and those that cross as a stream share theirs.
pub fn declared_arguments(function: &Function, arguments: &[Argument]) -> Vec<String> {
    let mut declared = declared_types(function);
    declared.extend(arguments.iter().map(|a| a.declared.clone()).filter(|declared| !declared.is_empty()));
    declared.extend(function.takes_a_stream().then(|| parcel::PARAMETERS.to_string()));
    declared
}

/// The C parameters for the result: `out`, if it is needed, and the slots.
pub fn declared_result(function: &Function) -> Vec<String> {
    let mut declared = Vec::new();
    if needs_out(function) {
        declared.push("out: *mut u64".to_string());
    }
    let slots = slots(function).enumerate();
    declared.extend(slots.map(|(i, object)| format!("slot{i}: *mut {}", object.path)));
    declared
}

fn results(function: &Function) -> impl Iterator<Item = &Shape> {
    [Some(&function.result), function.error.as_ref()].into_iter().flatten()
}

pub fn needs_out(function: &Function) -> bool {
    results(function).any(|shape| words(shape) > 1)
}

pub fn slots(function: &Function) -> impl Iterator<Item = &Object> {
    results(function).flat_map(objects)
}

/// The statements that make the arguments.
pub fn prepared(function: &Function, arguments: &[Argument]) -> String {
    // Moves first: whichever way the wrapper returns, the caller's storage is then empty.
    let (moves, others): (Vec<_>, Vec<_>) = arguments.iter().partition(|a| a.moves);
    let mut body = String::new();
    if function.takes_a_stream() {
        let _ = writeln!(body, "            {}", parcel::reader(function.takes_deep_data()));
    }
    for argument in moves.into_iter().chain(others) {
        let _ = writeln!(body, "            {}", argument.prepared);
    }
    body
}

/// The statements that hand each text or list that the call may have changed back to Blood.
fn given_back(function: &Function) -> String {
    let parameters = function.parameters.iter().enumerate();
    let changed = parameters.clone().filter_map(|(i, (_, shape))| Some((i, shape.changed_buffer()?)));
    let lists = parameters.filter_map(|(i, (_, shape))| match shape {
        Shape::Ref { mutable: true, to } => match **to {
            Shape::Values { number, .. } => Some((i, number)),
            _ => None,
        },
        _ => None,
    });
    let lists = lists.fold(String::new(), |mut body, (i, number)| {
        let list = format!("<{}>::give_list(a{i})", erased::path(number));
        let _ = writeln!(body, "            unsafe {{ a{i}_out.cast::<[u64; 3]>().write({list}) }};");
        body
    });
    changed.fold(String::new(), |mut body, (i, shape)| {
        let buffer = buffer(shape, &format!("a{i}"));
        let _ = writeln!(body, "            unsafe {{ a{i}_out.write(hand_over({buffer})) }};");
        body
    }) + &lists
}

/// The statement that has to come first if [`stored`] writes a stream.
pub fn buffers(function: &Function) -> String {
    if function.gives_a_stream() { format!("            {}\n", parcel::KEPT) } else { String::new() }
}

/// The statement that hands the variable `value` to Blood and gives the `Reply`.
pub fn stored(function: &Function) -> String {
    let mut slots = 0;
    let mut store = |shape, status| {
        let stored = encode(shape, "value", 0, &mut slots);
        format!("{{ let mut word = 0; unsafe {{ {stored}}} Reply {{ status: {status}, word }} }}")
    };
    let result = store(&function.result, 0);
    let turned = if function.is_turned {
        "            let value = rt::option::Option::transpose(value);\n"
    } else {
        ""
    };
    turned.to_string()
        + &match &function.error {
            None => format!("            {result}\n"),
            Some(error) => format!(
                "            match value {{\n                rt::result::Result::Ok(value) => {result}\n                \
             rt::result::Result::Err(value) => {}\n            }}\n",
                store(error, 1)
            ),
        }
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
