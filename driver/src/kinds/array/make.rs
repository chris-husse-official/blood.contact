//! Its code in the wrappers, and its part of the view. How its elements become words, and come back, is in `encode/fields.rs`.

use super::take::Joined;
use crate::kinds::{scalar::make as scalar, tuple::make as tuple};
use crate::subset::{Field, Function, Variant};
use crate::view::{Own, type_use};
use std::fmt::Display;

/// As a pattern or an expression, with `field(i)` for its i-th element.
pub fn source(variant: &Variant, field: impl Fn(usize) -> String) -> String {
    let all: String = (0..variant.fields.len()).map(|i| field(i) + ", ").collect();
    format!("[{all}]")
}

/// The arguments of a call, those for the elements of an array or for the parts of a tuple as one.
pub fn joined(function: &Function, mut all: Vec<String>) -> Vec<String> {
    for Joined { at, len, is_tuple } in function.joined.iter().rev() {
        let range = *at..at + len;
        let parts = all[range.clone()].join(", ");
        all.splice(range, [if *is_tuple { format!("({parts},)") } else { format!("[{parts}]") }]);
    }
    all
}

/// The type in the view.
pub fn json(of: String, len: impl Display) -> String {
    format!(r#"{{"kind": "array", "of": {of}, "len": {len}}}"#)
}

/// One that Blood has as a list of this length.
pub fn json_of_listed(of: String, len: u64) -> String {
    format!(r#"{{"kind": "vec", "of": {of}, "flat": false, "len": {len}}}"#)
}

/// Blood has no array of what it cannot copy.
pub fn json_of_several(elements: &[Field], own: Own<'_>) -> String {
    match elements {
        [] => scalar::json("unit"),
        [one] => type_use(&one.shape, own),
        parts => tuple::json(parts.iter().map(|part| type_use(&part.shape, own))),
    }
}
