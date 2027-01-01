//! Its code in the wrappers, and its part of the view.

use crate::encode::{encode as encode_any, hand_over, put_slice};
use crate::subset::Shape;
use crate::wrappers::{Argument, length};

/// Of a `&str`.
pub const LENT_WORDS: usize = 2;

/// Of a `String`: a buffer that changes hands.
pub const WORDS: usize = 3;

pub fn encode_lent(value: &str, at: usize) -> String {
    put_slice(value, at)
}

pub fn encode(value: &str, at: usize) -> String {
    hand_over(at, &buffer(value))
}

/// A `Cow` crosses as what it can be turned into.
pub fn encode_cow(owned: &Shape, value: &str, at: usize, slots: &mut usize) -> String {
    encode_any(owned, &format!("{value}.into_owned()"), at, slots)
}

/// The `Vec` that Blood takes over.
pub fn buffer(value: &str) -> String {
    format!("{value}.into_bytes()")
}

pub fn decode(words: &str, at: usize) -> String {
    format!("rt::string::String::from_utf8_unchecked(given_list::<u8>({words}[{at}], {words}[{}]))", at + 1)
}

/// Blood's `str` is always UTF-8.
pub fn argument_lent(a: &str) -> Argument {
    let len = length(a);
    Argument::new(
        a,
        format!("{a}: *const u8, {a}_len: u64"),
        format!("rt::str::from_utf8_unchecked(slice({a}, {len}))"),
    )
}

pub fn argument(a: &str) -> Argument {
    let len = length(a);
    Argument::new(
        a,
        format!("{a}: *const u8, {a}_len: u64"),
        format!("rt::string::String::from(rt::str::from_utf8_unchecked(slice({a}, {len})))"),
    )
}

/// `&str` in the view.
pub fn json_lent() -> String {
    r#"{"kind": "str"}"#.into()
}

/// `String` in the view.
pub fn json() -> String {
    r#"{"kind": "string"}"#.into()
}
