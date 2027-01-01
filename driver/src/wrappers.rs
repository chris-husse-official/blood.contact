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

mod allocator;
mod runtime;
mod sizes;

pub use self::sizes::{sized_function, takes};

use self::sizes::for_each_size;
use crate::closures;
use crate::encode::{buffer, checked, decode, encode, words};
use crate::erased;
use crate::kinds::{data::make as data, element::make as element, exact::make as exact, serde::make as serde};
pub use crate::kinds::serde::make::{SERDE, future};
use crate::operations::operations;
use crate::parcel;
use crate::subset::{Crate, Function, Nested, Object, Shape, is_loose};
use std::fmt::Write;

/// A plain value or a `Copy` object of more words than this is passed as a pointer to them.
pub const REGISTER_WORDS: usize = 4;

/// The source of the module that holds all wrappers.
pub fn module(krate: &Crate) -> String {
    let mut source = format!("mod __blood_wrappers {{{}", runtime::source(krate));
    if krate.is_generic() {
        source += &element::source(krate.keeps_serde_values());
        source += &exact::source(&krate.exact);
    }
    for shape in &krate.types {
        if let Shape::Object(object) = shape {
            source += &drop_wrapper(object, krate).unwrap_or_default();
        }
    }
    if krate.uses_streams() {
        source += &parcel::module(&krate.data, &krate.foreign);
        source += &parcel::shared_wrappers(krate);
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
        source += &serde::bridge(krate);
    }
    if krate.serde.is_some() {
        source += &serde::values(krate);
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

impl Argument {
    /// The variable `a` is the value of `prepared`, and the argument itself.
    pub fn new(a: &str, declared: String, prepared: String) -> Argument {
        let prepared = format!("let {a} = unsafe {{ {prepared} }};");
        Argument { declared, prepared, passed: a.into(), moves: false }
    }
}

pub fn argument(i: usize, shape: &Shape) -> Argument {
    let a = format!("a{i}");
    let new = |declared: String, prepared: String| Argument::new(&a, declared, prepared);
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
            let list = crate::encode::element(how, number, &format!("{a} as usize as *const u64, {len}"));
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
            let (value, passed) = data::argument(source, *passed, &a);
            let prepared = format!("let {a} = {value};");
            Argument { declared: String::new(), prepared, passed, moves: false }
        }
        Shape::Closure(closure) => closures::argument(&a, closure),
        Shape::Message { .. } | Shape::Copied(_) | Shape::Cow(_) | Shape::Definition(_) => {
            unreachable!("refused as a parameter")
        }
        Shape::Element { number, .. } => {
            Argument { moves: true, ..new(format!("{a}: *const u64"), crate::encode::element("take", *number, &a)) }
        }
        Shape::Rows(_) => {
            let (declared, prepared) = plain_argument(&a, shape);
            Argument { moves: true, ..new(declared, prepared) }
        }
        Shape::Values { number, .. } => {
            Argument { moves: true, ..new(format!("{a}: *const u64"), crate::encode::element("take_list", *number, &a)) }
        }
        Shape::Value { of, owned, list } => serde::argument(&a, *of, *owned, *list),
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
                ..new(format!("{a}: *const u64"), crate::encode::element("lent", *number, &a))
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
    let types = serde::named_types(function);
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

/// The statements that say of which types of Blood the call may make values.
pub fn types(function: &Function) -> String {
    serde::types(function) + &element::types(function)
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
    let mut declared = serde::declared_types(function);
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
