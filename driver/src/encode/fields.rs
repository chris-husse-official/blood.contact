//! Values that cross field by field, in words: structs and enums, and the types of Rust that are written like one. What each
//! of them is called, its own module says.

use super::{decode as decode_any, encode as encode_any, put, words as words_of};
use crate::kinds::{
    array::make as array, parts::make as parts, plain::make as plain_type, scalar::make as scalar,
    tuple::make as tuple,
};
use crate::subset::{Plain, PlainKind, Shape, Variant};
use std::fmt::Write;

impl Plain {
    /// Whether the first word says which variant it is.
    pub fn is_tagged(&self) -> bool {
        match self.kind {
            PlainKind::Enum(_)
            | PlainKind::Option
            | PlainKind::Ordering
            | PlainKind::Bound
            | PlainKind::Parts(_) => true,
            PlainKind::Unit
            | PlainKind::Struct(_)
            | PlainKind::Tuple
            | PlainKind::Array
            | PlainKind::Several => false,
        }
    }

    /// A variant as a pattern or an expression, with `field(i)` for its i-th field.
    fn source(&self, variant: &Variant, field: impl Fn(usize) -> String) -> String {
        match self.kind {
            PlainKind::Unit => scalar::UNIT.into(),
            PlainKind::Tuple => tuple::source(variant, field),
            PlainKind::Array | PlainKind::Several => array::source(variant, field),
            PlainKind::Struct(_)
            | PlainKind::Enum(_)
            | PlainKind::Option
            | PlainKind::Ordering
            | PlainKind::Bound
            | PlainKind::Parts(_) => plain_type::source(variant, field),
        }
    }

    /// What a `match` on a value has after the variants.
    fn rest(&self) -> &'static str {
        match self.kind {
            // The crate may say that there are more to come, and then rustc wants to hear about them.
            PlainKind::Parts(_) | PlainKind::Enum(_) => parts::REST,
            PlainKind::Unit
            | PlainKind::Struct(_)
            | PlainKind::Option
            | PlainKind::Ordering
            | PlainKind::Bound
            | PlainKind::Tuple
            | PlainKind::Array
            | PlainKind::Several => "",
        }
    }
}

/// The number of the variant, if there are several, and room for the largest one.
pub fn words(plain: &Plain) -> usize {
    let fields = |v: &Variant| v.fields.iter().map(|f| words_of(&f.shape)).sum::<usize>();
    plain.is_tagged() as usize + plain.variants.iter().map(fields).max().unwrap_or(0)
}

/// Where each field of a variant starts, for a value whose words start at `at`.
fn offsets(plain: &Plain, variant: &Variant, at: usize) -> Vec<usize> {
    let first = at + plain.is_tagged() as usize;
    let after = |i: usize| variant.fields[..i].iter().map(|f| words_of(&f.shape)).sum::<usize>();
    (0..variant.fields.len()).map(|i| first + after(i)).collect()
}

/// `field` says how the variable that a pattern binds to a field crosses.
pub fn encode(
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
            arms += &put(at, &number.to_string());
        }
        for (i, offset) in offsets(plain, variant, at).into_iter().enumerate() {
            arms += &encode_any(&field(&variant.fields[i].shape), &format!("f{i}"), offset, slots);
        }
        arms += "} ";
    }
    format!("match {value} {{ {arms}{}}} ", plain.rest())
}

pub fn decode(plain: &Plain, words: &str, at: usize) -> String {
    let source = |variant: &Variant| {
        let offsets = offsets(plain, variant, at);
        plain.source(variant, |i| decode_any(&variant.fields[i].shape, words, offsets[i]))
    };
    if !plain.is_tagged() {
        return source(&plain.variants[0]);
    }
    let arms = plain.variants.iter().enumerate().map(|(number, v)| format!("{number} => {}, ", source(v)));
    format!("match {words}[{at}] {{ {}_ => return PANICKED }}", arms.collect::<String>())
}
