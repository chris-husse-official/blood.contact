//! Its code in the wrappers, and its part of the view.

use crate::encode::{checked, put};
use crate::subset::{Shape, is_loose};
use crate::wrappers::{Argument, in_words};

pub const WORDS: usize = 1;

/// `()` as a pattern and as an expression.
pub const UNIT: &str = "()";

pub fn encode(name: &str, value: &str, at: usize) -> String {
    match name {
        "f32" | "f64" => put(at, &format!("{value}.to_bits() as u64")),
        "duration" => put(at, &format!("nanoseconds(&{value})")),
        _ => put(at, &format!("{value} as u64")),
    }
}

pub fn decode(name: &str, word: &str) -> String {
    match name {
        "bool" => format!("{word} != 0"),
        "char" => format!(
            "match char::from_u32({word} as u32) \
             {{ rt::option::Option::Some(c) => c, rt::option::Option::None => return PANICKED }}"
        ),
        "duration" => format!("duration({word})"),
        "f32" => format!("f32::from_bits({word} as u32)"),
        "f64" => format!("f64::from_bits({word})"),
        "usize" => checked("usize", "u64", word),
        "isize" => checked("isize", "i64", &format!("{word} as i64")),
        _ => format!("{word} as {name}"),
    }
}

pub fn argument(a: &str, name: &'static str) -> Argument {
    match name {
        "usize" => Argument::new(a, format!("{a}: u64"), checked("usize", "u64", a)),
        "isize" => Argument::new(a, format!("{a}: i64"), checked("isize", "i64", a)),
        name if !is_loose(name) => Argument::new(a, format!("{a}: {name}"), a.into()),
        name => {
            let (declared, prepared) = in_words(a, &Shape::Scalar(name));
            Argument::new(a, declared, prepared)
        }
    }
}

/// The type in the view: `unit` and `ordering` are two, too.
pub fn json(name: &str) -> String {
    format!(r#"{{"kind": "{name}"}}"#)
}
