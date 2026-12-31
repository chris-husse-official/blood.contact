//! Values as `u64` words, the same on every target:
//!
//! - a scalar is one word, sign-extended or as its bits; `&str` and `&[T]` are two, pointer and length;
//! - a plain struct is its fields in order;
//! - an enum or `Option` is the number of the variant, then room for the largest one;
//! - an owned `String` or `Vec` is three: pointer, length and capacity. Blood hands them to the function that
//!   takes the buffer over (see [`crate::wrappers`]);
//! - an error that is not plain is its text, as a `String`;
//! - an object is no word at all: it goes into its own slot;
//! - a `&` of an object is one, its address. A `&` of what is plain or `Copy` crosses as a copy.
//!
//! The functions here return Rust source.

use crate::subset::{Plain, PlainKind, Shape, Variant};
use std::fmt::Write;

pub fn words(shape: &Shape) -> usize {
    match shape {
        Shape::Scalar(_) | Shape::Ref { .. } => 1,
        Shape::Str | Shape::Slice { .. } => 2,
        Shape::String | Shape::Vec(_) | Shape::Message { .. } => 3,
        Shape::Object(_) => 0,
        Shape::Copied(shape) => words(shape),
        Shape::Plain(plain) => {
            let fields = |v: &Variant| v.fields.iter().map(|f| words(&f.shape)).sum::<usize>();
            plain.is_tagged() as usize + plain.variants.iter().map(fields).max().unwrap_or(0)
        }
    }
}

impl Plain {
    fn is_tagged(&self) -> bool {
        matches!(self.kind, PlainKind::Enum(_) | PlainKind::Option | PlainKind::Ordering)
    }

    /// A variant as a pattern or an expression, with `field(i)` for its i-th field.
    fn source(&self, variant: &Variant, field: impl Fn(usize) -> String) -> String {
        if let PlainKind::Unit = self.kind {
            return "()".into();
        }
        let fields = variant.fields.iter().enumerate().map(|(i, f)| format!("{}: {}", f.ident, field(i)));
        format!("{} {{ {} }}", variant.path, fields.collect::<Vec<_>>().join(", "))
    }
}

/// Where each field of a variant starts, for a value whose words start at `at`.
fn field_offsets(plain: &Plain, variant: &Variant, at: usize) -> Vec<usize> {
    let first = at + plain.is_tagged() as usize;
    let after = |i: usize| variant.fields[..i].iter().map(|f| words(&f.shape)).sum::<usize>();
    (0..variant.fields.len()).map(|i| first + after(i)).collect()
}

/// Statements that move the value of the variable `value` into the words of `out` from `at` on, and its
/// objects into `slot0`, `slot1`, .. in the order of the type. `slots` counts them.
///
/// None of them can panic after the first write, so a buffer or an object has one owner at any time: Rust, or
/// Blood after status 0 or 1. Only printing and dropping an error can panic, and it has no other parts.
pub fn encode(shape: &Shape, value: &str, at: usize, slots: &mut usize) -> String {
    match shape {
        Shape::Scalar("f32" | "f64") => format!("*out.add({at}) = {value}.to_bits() as u64; "),
        Shape::Scalar(_) => format!("*out.add({at}) = {value} as u64; "),
        Shape::Str | Shape::Slice { .. } => format!(
            "*out.add({at}) = {value}.as_ptr() as usize as u64; *out.add({}) = {value}.len() as u64; ",
            at + 1
        ),
        Shape::String => format!("hand_over(out.add({at}), {value}.into_bytes()); "),
        Shape::Vec(_) => format!("hand_over(out.add({at}), {value}); "),
        Shape::Message { has_display, .. } => {
            let format = if *has_display { "{e}" } else { "{e:?}" };
            format!(
                "hand_over(out.add({at}), text_of({value}, |e| rt::format!(\"{format}\")).into_bytes()); "
            )
        }
        Shape::Object(_) => {
            *slots += 1;
            format!("slot{}.write({value}); ", *slots - 1)
        }
        Shape::Ref { mutable: true, .. } => {
            format!("*out.add({at}) = rt::ptr::from_mut({value}) as usize as u64; ")
        }
        Shape::Ref { .. } => format!("*out.add({at}) = rt::ptr::from_ref({value}) as usize as u64; "),
        // `value` is a `&`. So are the fields that a pattern finds behind it.
        Shape::Copied(copied) => match &**copied {
            Shape::Plain(plain) => {
                encode_plain(plain, value, at, slots, |f| Shape::Copied(Box::new(f.clone())))
            }
            copied => encode(copied, &format!("(*{value})"), at, slots),
        },
        Shape::Plain(plain) => encode_plain(plain, value, at, slots, Shape::clone),
    }
}

/// `field` says how the variable that a pattern binds to a field crosses.
fn encode_plain(
    plain: &Plain,
    value: &str,
    at: usize,
    slots: &mut usize,
    field: impl Fn(&Shape) -> Shape,
) -> String {
    let mut arms = String::new();
    for (number, variant) in plain.variants.iter().enumerate() {
        let _ = write!(arms, "{} => {{ ", plain.source(variant, |i| format!("f{i}")));
        if plain.is_tagged() {
            let _ = write!(arms, "*out.add({at}) = {number}; ");
        }
        for (i, offset) in field_offsets(plain, variant, at).into_iter().enumerate() {
            arms += &encode(&field(&variant.fields[i].shape), &format!("f{i}"), offset, slots);
        }
        arms += "} ";
    }
    format!("match {value} {{ {arms}}} ")
}

/// An expression for the plain value whose words start at `at` in `words`. It returns status 2 from the
/// wrapper if the words are no such value.
pub fn decode(shape: &Shape, words: &str, at: usize) -> String {
    match shape {
        Shape::Scalar(name) => decode_scalar(name, &format!("*{words}.add({at})")),
        Shape::Plain(plain) => {
            let source = |variant: &Variant| {
                let offsets = field_offsets(plain, variant, at);
                plain.source(variant, |i| decode(&variant.fields[i].shape, words, offsets[i]))
            };
            if !plain.is_tagged() {
                return source(&plain.variants[0]);
            }
            let arms =
                plain.variants.iter().enumerate().map(|(number, v)| format!("{number} => {}, ", source(v)));
            format!("match *{words}.add({at}) {{ {}_ => return 2 }}", arms.collect::<String>())
        }
        _ => unreachable!("only plain values are passed as words"),
    }
}

fn decode_scalar(name: &str, word: &str) -> String {
    match name {
        "bool" => format!("{word} != 0"),
        "f32" => format!("f32::from_bits({word} as u32)"),
        "f64" => format!("f64::from_bits({word})"),
        "usize" => checked("usize", "u64", word),
        "isize" => checked("isize", "i64", &format!("{word} as i64")),
        _ => format!("{word} as {name}"),
    }
}

/// A 64-bit number as `usize` or `isize`, or status 2 if the target's pointers are too small for it.
pub fn checked(to: &str, from: &str, value: &str) -> String {
    format!(
        "match <{to} as rt::convert::TryFrom<{from}>>::try_from({value}) \
         {{ rt::result::Result::Ok(n) => n, rt::result::Result::Err(_) => return 2 }}"
    )
}
