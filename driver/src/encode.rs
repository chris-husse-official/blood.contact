//! Values as `u64` words, the same on every target:
//!
//! - a scalar is one word, sign-extended or as its bits, and a `Duration` its nanoseconds; `&str` and `&[T]` are two, pointer and length;
//! - a plain struct is its fields in order;
//! - a tuple or a short array is its parts in order;
//! - an enum, an `Option` or a `Bound` is the number of the variant, then room for the largest one;
//! - an owned `String` or `Vec` is three: pointer, length and capacity of a buffer that Blood takes over. A `Cow`
//!   is turned into one;
//! - an error that is not plain is its text, as a `String`;
//! - an object is no word at all: it goes into its own slot;
//! - a value of Blood's own type is [`erased::WORDS`], of which Rust reads and writes as many as it has;
//! - a `Vec` of such values is three, like any other: it is a list of Blood's on both ways;
//! - a `Vec` of what has such values in it is three: the address of a block of words, how many rows there are, and the
//!   room of the block. Whoever gets it owns the block, one of `malloc`, and takes the rows out of it one by one;
//! - a `&` of such a value or of an object is one, its address. A `&` of what is plain or `Copy` crosses as a copy;
//! - data of any other size is the six words that say where its stream is (see [`crate::parcel`]).
//!
//! Of a result, the first word is returned and the others go to memory (see [`crate::wrappers`]).
//!
//! The functions here return Rust source. Each asks one thing of all kinds of values, and every answer is in the module of its
//! kind.

pub mod fields;

use crate::kinds::{
    data::make as data, element::make as element, object::make as object, outcome::make as outcome,
    place::make as place, plain::make as plain_type, rows::make as rows, scalar::make as scalar,
    serde::make as serde, slice::make as slice, text::make as text,
};
use crate::subset::Shape;

/// Of a `&` or a `&mut` in a result, whatever it leads to.
const ADDRESS: usize = 1;

pub fn words(shape: &Shape) -> usize {
    match shape {
        Shape::Scalar(_) => scalar::WORDS,
        Shape::Str => text::LENT_WORDS,
        Shape::String => text::WORDS,
        Shape::Slice { mutable, element } => slice::words(*mutable, element),
        Shape::Vec(_) | Shape::Values { .. } => slice::LIST_WORDS,
        Shape::Message { .. } => outcome::WORDS,
        Shape::Rows(_) => rows::WORDS,
        Shape::Object(_) => object::WORDS,
        Shape::Ref { .. } => ADDRESS,
        Shape::Element { .. } => element::WORDS,
        Shape::Value { .. } => serde::WORDS,
        Shape::Nested(_) => data::WORDS,
        Shape::Plain(plain) => fields::words(plain),
        Shape::Copied(shape) | Shape::Cow(shape) => words(shape),
        Shape::Definition(_) => unreachable!("no use of a type"),
        Shape::Closure(_) => unreachable!("only a parameter"),
    }
}

/// Whether the first word says which variant it is.
pub fn is_tagged(shape: &Shape) -> bool {
    matches!(shape, Shape::Plain(plain) if plain.is_tagged())
}

/// Statement that stores word number `at` of a result.
pub fn put(at: usize, word: &str) -> String {
    match at {
        0 => format!("word = {word}; "),
        _ => format!("*out.add({at}) = {word}; "),
    }
}

/// Statement that gives the `Vec` `buffer` to Blood, as three words from number `at` on.
pub fn hand_over(at: usize, buffer: &str) -> String {
    let parts: String = (0..3).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
    format!("{{ let parts = hand_over({buffer}); {parts}}} ")
}

/// Statements for what is lent as it is in memory: where it starts, and how long it is.
pub fn put_slice(value: &str, at: usize) -> String {
    put(at, &format!("{value}.as_ptr() as usize as u64")) + &put(at + 1, &format!("{value}.len() as u64"))
}

/// Statements that move the value of the variable `value` into words from number `at` on (word 0 is the variable
/// `word`, the others are in `out`), and its objects into `slot0`, `slot1`, .. in the order of the type. `slots`
/// counts them.
///
/// None of them can panic after the first write, so a buffer or an object has one owner at any time: Rust, or
/// Blood after status 0 or 1. Only printing and dropping an error can panic, and it has no other parts.
pub fn encode(shape: &Shape, value: &str, at: usize, slots: &mut usize) -> String {
    match shape {
        Shape::Scalar(name) => scalar::encode(name, value, at),
        Shape::Str => text::encode_lent(value, at),
        Shape::String => text::encode(value, at),
        Shape::Cow(owned) => text::encode_cow(owned, value, at, slots),
        Shape::Slice { mutable: true, element } => place::encode_all(element, value, at),
        Shape::Slice { mutable: false, element } => slice::encode(element, value, at),
        Shape::Vec(of) => slice::encode_numbers(of, value, at),
        Shape::Values { number, .. } => slice::encode_values(*number, value, at),
        Shape::Message { has_display, .. } => outcome::encode(*has_display, value, at),
        Shape::Object(_) => object::encode(value, slots),
        Shape::Rows(row) => rows::encode(row, value, at, slots),
        Shape::Element { .. } => element::encode(value, at),
        Shape::Value { of, list, .. } => serde::encode(*of, *list, value, at),
        Shape::Nested(nested) => data::encode(nested, value, at),
        Shape::Ref { mutable: true, to } => place::encode(to, value, at),
        Shape::Ref { mutable: false, to } => encode_lent(to, value, at),
        Shape::Copied(copied) => plain_type::encode_copied(copied, value, at, slots),
        Shape::Plain(plain) => fields::encode(plain, value, at, slots, Shape::clone),
        Shape::Definition(_) => unreachable!("no use of a type"),
        Shape::Closure(_) => unreachable!("only a parameter"),
    }
}

/// The same for a `&` that stays one: the address of what it leads to.
fn encode_lent(to: &Shape, value: &str, at: usize) -> String {
    match to {
        Shape::Element { .. } => element::encode_lent(value, at),
        Shape::Object(_)
        | Shape::Scalar(_)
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
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => object::encode_lent(value, at),
    }
}

/// The `Vec` that Blood takes over for the `String` or the `Vec` `value`.
pub fn buffer(shape: &Shape, value: &str) -> String {
    match shape {
        Shape::String => text::buffer(value),
        Shape::Vec(of) => slice::buffer(of, value),
        _ => unreachable!("owns no buffer"),
    }
}

/// An expression for the plain value whose words start at `at` in the array `words`. It returns from the wrapper,
/// as a panic does, if the words are no such value.
pub fn decode(shape: &Shape, words: &str, at: usize) -> String {
    match shape {
        Shape::Scalar(name) => scalar::decode(name, &format!("{words}[{at}]")),
        Shape::String => text::decode(words, at),
        Shape::Vec(of) => slice::decode_numbers(of, words, at),
        Shape::Values { number, .. } => slice::decode_values(*number, words, at),
        Shape::Element { number, .. } => element::decode(*number, words, at),
        Shape::Rows(row) => rows::decode(row, words, at),
        Shape::Plain(plain) => fields::decode(plain, words, at),
        Shape::Str
        | Shape::Slice { .. }
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Object(_)
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => unreachable!("only plain values are passed as words"),
    }
}

/// What an expression of [`decode`] does with words that are no value.
pub const REFUSED: &str = "return PANICKED";

/// A 64-bit number as `usize` or `isize`, or status 2 if the target's pointers are too small for it.
pub fn checked(to: &str, from: &str, value: &str) -> String {
    format!(
        "match <{to} as rt::convert::TryFrom<{from}>>::try_from({value}) \
         {{ rt::result::Result::Ok(n) => n, rt::result::Result::Err(_) => return PANICKED }}"
    )
}
