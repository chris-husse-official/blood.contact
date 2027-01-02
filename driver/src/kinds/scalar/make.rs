//! Its code in the wrappers, and its part of the view.

use crate::encode::{checked, put};
use crate::kinds::known::make as known;
use crate::kinds::known::take::is_known;
use crate::subset::{Shape, is_loose};
use crate::wrappers::{Argument, in_words};

pub fn words(name: &str) -> usize {
    if is_known(name) { known::words(name) } else { 1 }
}

/// `()` as a pattern and as an expression.
pub const UNIT: &str = "()";

pub fn encode(name: &str, value: &str, at: usize) -> String {
    if is_known(name) {
        return known::encode(name, value, at);
    }
    match name {
        "f32" | "f64" => put(at, &format!("{value}.to_bits() as u64")),
        _ => put(at, &format!("{value} as u64")),
    }
}

/// An expression for the value whose words start at `at` in the array `words`.
pub fn decode_at(name: &str, words: &str, at: usize) -> String {
    if is_known(name) { known::decode(name, words, at) } else { decode(name, &format!("{words}[{at}]")) }
}

fn decode(name: &str, word: &str) -> String {
    match name {
        "bool" => format!("{word} != 0"),
        "char" => format!(
            "match char::from_u32({word} as u32) \
             {{ rt::option::Option::Some(c) => c, rt::option::Option::None => return PANICKED }}"
        ),
        "f32" => format!("f32::from_bits({word} as u32)"),
        "f64" => format!("f64::from_bits({word})"),
        "usize" => checked("usize", "u64", word),
        "isize" => checked("isize", "i64", &format!("{word} as i64")),
        _ => format!("{word} as {name}"),
    }
}

pub fn argument(a: &str, name: &'static str) -> Argument {
    let (declared, prepared) = taken(a, name);
    Argument::new(a, declared, prepared)
}

/// The C parameters for it, and the expression that makes the value of them.
pub fn taken(a: &str, name: &'static str) -> (String, String) {
    match name {
        "usize" => (format!("{a}: u64"), checked("usize", "u64", a)),
        "isize" => (format!("{a}: i64"), checked("isize", "i64", a)),
        name if !is_loose(name) => (format!("{a}: {name}"), a.into()),
        name => known::argument(a, name).unwrap_or_else(|| in_words(a, &Shape::Scalar(name))),
    }
}

/// The type in the view: `unit` and `ordering` are two, too.
pub fn json(name: &'static str) -> String {
    format!(r#"{{"kind": "{}"}}"#, known::in_blood(name))
}
