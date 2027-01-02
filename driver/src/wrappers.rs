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
//! The call itself stands outside `unsafe`, so rustc checks that it is a safe one. Only what the view calls `unsafe`, and what needs
//! a feature of the processor that the wrapper has asked for, is called inside.

mod allocator;
mod runtime;
pub mod sizes;

pub use self::sizes::{for_each_size, sized_function, takes};
pub use crate::kinds::serde::make::{SERDE, future};

use crate::encode::{checked, decode, encode, words};
use crate::kinds::operation::make::operations;
use crate::kinds::element::back::told;
use crate::kinds::{
    apart::make as apart, array::make as array, closure::make as closure, data::lent, data::make as data, element::make as element,
    exact::make as exact, forever::make as forever, object::make as object, option::make as option, outcome::make as outcome, own_trait::make as own_trait,
    place::make as place, poll::make as poll, rows::make as rows, scalar::make as scalar, serde::make as serde,
    slice::make as slice, text::make as text, tuple::make as tuple,
};
use crate::{parcel, registered};
use crate::subset::{Care, Crate, Function, Object, Shape};
use std::fmt::Write;

/// A plain value or a `Copy` object of more words than this is passed as a pointer to them.
pub const REGISTER_WORDS: usize = 4;

/// The source of the module that holds all wrappers.
pub fn module(krate: &Crate) -> String {
    let mut source = format!("mod __blood_wrappers {{{}", runtime::source(krate));
    source += &registered::source(&krate.registered);
    if krate.is_generic() || !krate.own_traits.is_empty() {
        source += &element::source(krate.keeps_serde_values());
        source += &exact::source(&krate.exact);
        if let Some(count) = krate.apart {
            source += &apart::source(&krate.number_symbol(), count);
        }
    }
    for shape in &krate.types {
        if let Shape::Object(object) = shape {
            source += &object::drop_wrapper(object, krate).unwrap_or_default();
        }
    }
    if krate.uses_streams() {
        source += &parcel::module(&krate.data, &krate.foreign);
        source += &parcel::shared_wrappers(krate);
    }
    if krate.functions.iter().any(Function::takes_a_closure) || !krate.own_traits.is_empty() {
        source += closure::PRELUDE;
    }
    krate.own_traits.iter().for_each(|own| source += &own_trait::source(own));
    for f in krate.functions.iter().chain(&krate.helpers) {
        let argument = |i, shape: &_| if f.by_place.contains(&i) { place::argument_at(i, shape) } else { argument(i, shape) };
        source += &wrapper(f, &f.symbol, krate, argument);
        if let Some(symbol) = &f.lent_symbol {
            source +=
                &wrapper(
                    f,
                    symbol,
                    krate,
                    |i, shape| {
                        if i == 0 { place::lent_self(shape) } else { argument(i, shape) }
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

/// Runs the crate's function that gets the thread ready, if there is one.
pub fn entered(krate: &Crate) -> String {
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

/// For the parameter number `i`, whose variable is `a<i>`.
pub fn argument(i: usize, shape: &Shape) -> Argument {
    if let Some(some) = shape.optional() {
        return option::argument(i, some);
    }
    // For Blood it is its part, which crosses as it does alone.
    if let Shape::Plain(plain) = shape
        && let Some(part) = plain.only_part()
    {
        return tuple::argument_of_one(i, part);
    }
    let a = &format!("a{i}");
    match shape {
        Shape::Scalar(name) => scalar::argument(a, name),
        Shape::Str => text::argument_lent(a),
        Shape::String => text::argument(a),
        Shape::Slice { mutable, element, is_vec } => slice::argument(a, *mutable, element, *is_vec),
        Shape::Vec(of) => slice::argument_numbers(a, of),
        Shape::Values { number, .. } => slice::argument_values(a, *number),
        Shape::Plain(_) => {
            let (declared, prepared) = in_words(a, shape);
            Argument { moves: shape.holds_element(), ..Argument::new(a, declared, prepared) }
        }
        Shape::Object(object) => object::argument(a, object),
        Shape::Element { number, .. } => element::argument(a, *number),
        Shape::Rows(_) => rows::argument(a, shape),
        Shape::Value { of, owned, list } => serde::argument(a, *of, *owned, *list),
        Shape::Nested(nested) => data::argument(a, nested),
        Shape::Closure(closure) => closure::argument(a, closure),
        Shape::Ref { mutable: true, to } => place::argument(i, to),
        Shape::Ref { mutable: false, to } => lent(i, to),
        Shape::Message { .. } | Shape::Copied(_) | Shape::Cow(_) | Shape::Definition(_) => {
            unreachable!("refused as a parameter")
        }
    }
}

/// The same for a `&` to such a value.
pub fn lent(i: usize, to: &Shape) -> Argument {
    let a = &format!("a{i}");
    match to {
        Shape::Object(object) => object::argument_lent(a, object),
        Shape::Element { like: true, .. } => element::argument_like(a),
        Shape::Element { number, .. } => element::argument_lent(a, *number),
        Shape::Value { of, owned, list } => serde::argument_lent(a, *of, *owned, *list),
        Shape::Scalar(_)
        | Shape::Str
        | Shape::Slice { .. }
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Plain(_)
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Values { .. }
        | Shape::Rows(_)
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => lent_words(a, to),
    }
}

/// Of a `&` to what crosses as words, Rust gets one to a copy.
fn lent_words(a: &str, to: &Shape) -> Argument {
    let (declared, prepared) = in_words(a, to);
    if to.holds_element() {
        // What stays Blood's in it, nobody drops.
        let prepared = format!("rt::mem::ManuallyDrop::new({{ {prepared} }})");
        return Argument { passed: format!("&*{a}"), ..Argument::new(a, declared, prepared) };
    }
    Argument { passed: format!("&{a}"), ..Argument::new(a, declared, prepared) }
}

/// The length that comes with the address `a`.
pub fn length(a: &str) -> String {
    checked("usize", "u64", &format!("{a}_len"))
}

/// How many words a `Copy` object crosses as, if it is small enough.
pub fn in_registers(shape: &Shape) -> Option<usize> {
    let Shape::Object(object) = shape else { return None };
    object::in_registers(object)
}

/// The C parameters for a value that crosses as words, and the expression that makes it from them.
pub fn in_words(a: &str, shape: &Shape) -> (String, String) {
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
    let all = arguments.iter().enumerate().map(|(i, a)| {
        let of = function.unwrapped.iter().find(|(at, _)| *at == i).map_or("", |(_, of)| of);
        let (before, after) = function.behind.iter().find(|(at, ..)| *at == i).map_or(("", ""), |(_, before, after)| (before, after));
        format!("{before}{}{of}{after}", a.passed)
    });
    let all: Vec<String> = array::joined(function, all.collect());
    let types = serde::named_types(function);
    let (before, after) = &function.around;
    let call = |mut all: Vec<String>| {
        if !function.through.is_empty() {
            all[0] = format!("{}({})", function.through, all[0]);
        }
        function.pinned.iter().for_each(|(i, around)| all[*i] = around.put(&all[*i]));
        // This one Blood does not give.
        function.polled.iter().for_each(|polled| all.insert(polled.context, poll::CONTEXT.into()));
        careful(function, format!("{}{types}({})", function.path, all.join(", ")))
    };
    match &function.polled {
        None => format!("{before}{}{after}", call(all)),
        Some(polled) => poll::future(polled, &all, |all| {
            let value = call(all);
            if before.is_empty() && after.is_empty() { value } else { format!("{value}.map(|value| {before}value{after})") }
        }),
    }
}

/// The `call` after what it asks of the processor, and as `unsafe` if rustc would not have it otherwise.
fn careful(function: &Function, call: String) -> String {
    let Care { is_unsafe, features } = &function.care;
    if !is_unsafe && features.is_none() {
        return call;
    }
    let asks = features.iter().flat_map(|(finds, features)| features.iter().map(move |name| (finds, name))).map(|(finds, name)| {
        let name_of = &function.name;
        format!(r#"assert!(rt::arch::{finds}!("{name}"), "the processor does not have `{name}`, which `{name_of}` needs"); "#)
    });
    format!("{{ {}unsafe {{ {call} }} }}", asks.collect::<String>())
}

/// The wrapper `symbol` for the function, with its arguments as `argument` prepares them.
fn wrapper(
    function: &Function,
    symbol: &str,
    krate: &Crate,
    argument: impl Fn(usize, &Shape) -> Argument,
) -> String {
    let arguments = function.parameters.iter().enumerate().map(|(i, (_, shape))| {
        let (kept, mut argument) = lent::kept(&format!("a{i}"), shape, argument(i, shape));
        argument.prepared += &kept;
        if function.for_ever.contains(&i) { forever::argument(i, shape, argument) } else { argument }
    });
    let arguments: Vec<Argument> = arguments.collect();
    let mut declared = declared_result(function);
    declared.extend(declared_arguments(function, &arguments));
    let mut call = call(function, &arguments);
    if let Some(awaited) = &function.awaited {
        // The call is a part of the future: it may need the runtime as well.
        let waits = if awaited.with_local { "wait_with_local" } else { &awaited.block_on };
        call = format!("{waits}({})", future(function, "", &call));
    }
    let enter =
        if function.awaited.is_some() { String::new() } else { format!("            {}\n", entered(krate)) };
    let body = format!(
        "{}{enter}{}{}            let value = {call};\n{}{}",
        buffers(function),
        types(function, krate),
        prepared(function, &arguments),
        told(function),
        stored_and_back(function)
    );
    if function.elements.is_empty() {
        extern_function(symbol, &declared, &body)
    } else {
        sized_function(symbol, function, krate, &declared, &body)
    }
}

/// The statements that say of which types of Blood the call may make values.
pub fn types(function: &Function, krate: &Crate) -> String {
    serde::types(function) + &element::types(function, krate)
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
    results(function).flat_map(slots_in)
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
    let turned = if function.is_turned { outcome::TURNED } else { "" };
    turned.to_string()
        + &match &function.error {
            None => format!("            {result}\n"),
            Some(error) => outcome::stored(&result, &store(error, 1)),
        }
}

/// The same with what the call has changed, which goes back last: the result can be a copy of what it borrows from that.
fn stored_and_back(function: &Function) -> String {
    let (stored, back) = (stored(function), place::given_back(function));
    if back.is_empty() { stored } else { format!("            let reply = {{\n{stored}            }};\n{back}            reply\n") }
}

/// The objects in a result, in the order in which [`encode`] numbers their slots.
pub fn slots_in(shape: &Shape) -> Vec<&Object> {
    match shape {
        Shape::Object(object) => vec![object],
        Shape::Copied(shape) => slots_in(shape),
        Shape::Plain(plain) => {
            plain.variants.iter().flat_map(|v| &v.fields).flat_map(|f| slots_in(&f.shape)).collect()
        }
        Shape::Scalar(_)
        | Shape::Str
        | Shape::Slice { .. }
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Ref { .. }
        | Shape::Element { .. }
        | Shape::Values { .. }
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => Vec::new(),
    }
}
