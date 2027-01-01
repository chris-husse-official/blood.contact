//! Its code in the wrappers, and its part of the view.

use super::runtime::VALUE;
use crate::encode::put;
use crate::erased::{self, Parameter};
use crate::kinds::serde::runtime::BOUNDS;
use crate::subset::Function;
use crate::view::{list, string};
use crate::wrappers::Argument;
use std::fmt::Write;

/// The part of the wrappers that says what they do with a value, whichever type stands for its own.
pub fn source(uses_serde: bool) -> String {
    VALUE.replace("@SERDE@", if uses_serde { BOUNDS } else { "" })
}

/// The statements that say of which types the call may make values.
pub fn types(function: &Function) -> String {
    let mut body = String::new();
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

/// The type parameters that Blood gives, if there are some, and what each needs.
pub fn parameters_json(elements: &[Parameter]) -> String {
    let one = |p: &Parameter| {
        format!(
            r#"{{"name": {}, "needs": {}{}}}"#,
            string(&p.name),
            list(p.needs.iter().map(|need| string(need))),
            if p.is_exact { r#", "exact": true"# } else { "" }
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
    put(at, &format!("{value}.address()"))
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

/// The type in the view.
pub fn json(name: &str) -> String {
    format!(r#"{{"kind": "element", "name": {}}}"#, string(name))
}
