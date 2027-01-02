//! Its code in the wrappers, and its part of the view.

use super::runtime::VALUE;
use crate::encode::put;
use crate::erased::{self, Parameter};
use crate::kinds::serde::runtime::BOUNDS;
use crate::kinds::apart::make as apart;
use crate::subset::{Crate, Function, Shape};
use crate::view::{list, name_of, string};
use crate::wrappers::Argument;
use std::fmt::Write;

/// The part of the wrappers that says what they do with a value, whichever type stands for its own.
pub fn source(uses_serde: bool) -> String {
    VALUE.replace("@SERDE@", if uses_serde { BOUNDS } else { "" })
}

/// The statements that say of which types the call may make values.
pub fn types(function: &Function, krate: &Crate) -> String {
    let mut body = String::new();
    for (p, element) in function.elements.iter().enumerate().filter(|(_, e)| e.is_made()) {
        let of = format!("<{} as Value>", erased::path(p));
        let _ = writeln!(
            body,
            "            let _making{p} = unsafe {{ crate::__blood_any::expect({of}::NUMBER, g{p}, {of}::WORDS, &{:?}) }};",
            if element.is_apart { apart::operations(element, krate) } else { Vec::new() }
        );
    }
    body
}

/// The future of a function that is started, which says of which types it may make values: it goes on after the call, on any thread.
pub fn telling(function: &Function, future: String) -> String {
    let made = function.elements.iter().enumerate().filter(|(_, e)| e.is_made() && !e.is_apart);
    made.fold(future, |future, (p, _)| {
        let of = format!("<{} as Value>", erased::path(p));
        format!("unsafe {{ crate::__blood_any::telling({of}::NUMBER, g{p}, {of}::WORDS, {future}) }}")
    })
}

/// The type parameters that Blood gives, if there are some, and what each needs.
pub fn parameters_json(elements: &[Parameter]) -> String {
    let one = |p: &Parameter| {
        format!(
            r#"{{"name": {}, "needs": {}{}{}}}"#,
            name_of(&p.name),
            list(p.needs.iter().map(|need| string(need))),
            if p.is_made() { r#", "made": true"# } else { "" },
            if p.is_apart { r#", "apart": true"# } else if p.is_exact { r#", "exact": true"# } else { "" }
        )
    };
    match elements {
        [] => String::new(),
        all => format!(r#", "elements": {}"#, list(all.iter().map(one))),
    }
}

/// As many as the largest value has.
pub const WORDS: usize = erased::WORDS;

/// An expression for what the function `how` of the wrappers' trait `Value` makes of `from`.
pub fn call(how: &str, number: usize, from: &str) -> String {
    format!("<{}>::{how}(g{number}, {from})", erased::path(number))
}

pub fn encode(value: &str, at: usize) -> String {
    match at {
        0 => format!("word = {value}.give(out); "),
        _ => format!("{value}.give_all(out.add({at})); "),
    }
}

/// A `&` in a result: where the words of the value are.
pub fn encode_lent(value: &str, at: usize) -> String {
    put(at, &format!("placed({value}.address())"))
}

pub fn decode(number: usize, words: &str, at: usize) -> String {
    call("take", number, &format!("{words}.as_ptr().add({at})"))
}

pub fn argument(a: &str, number: usize) -> Argument {
    Argument { moves: true, ..Argument::new(a, format!("{a}: *const u64"), call("take", number, a)) }
}

/// The value stays Blood's: it is a copy of its bits that the function sees, and nobody drops that.
pub fn argument_lent(a: &str, number: usize) -> Argument {
    Argument {
        passed: format!("&*{a}"),
        ..Argument::new(a, format!("{a}: *const u64"), call("lent", number, a))
    }
}

/// The value is Rust's for the call, and goes back to where it was when the wrapper ends, whatever happens.
pub fn argument_changed(a: &str, number: usize) -> Argument {
    let value = call("lent", number, a);
    let prepared = format!("let mut {a} = ChangedValue {{ value: unsafe {{ {value} }}, to: {a} }};");
    Argument { declared: format!("{a}: *mut u64"), prepared, passed: format!("&mut *{a}"), moves: true }
}

/// A value that is only like one of the parameter: its glue comes with it.
pub fn argument_like(a: &str) -> Argument {
    let made = format!("{}::new({a})", erased::path_of_asked());
    Argument { passed: format!("&{a}"), ..Argument::new(a, format!("{a}: *const u64"), made) }
}

/// The type in the view.
pub fn json(name: &str) -> String {
    format!(r#"{{"kind": "element", "name": {}}}"#, name_of(name))
}

/// The type parameter of which what stands in the parameter of a function is only like a value.
pub fn like(shape: &Shape) -> Option<usize> {
    let Shape::Ref { to, .. } = shape else { return None };
    if let Shape::Element { number, like: true, .. } = **to { Some(number) } else { None }
}

/// What the view says of a parameter besides its type: whether what stands there need only be like a value of the parameter.
pub fn like_json(shape: &Shape) -> &'static str {
    if like(shape).is_some() { r#", "like": true"# } else { "" }
}
