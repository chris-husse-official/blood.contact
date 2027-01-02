//! Its code in the wrappers, and its part of the view. How its parts become words, and come back, is in `encode/fields.rs`.

use crate::subset::{Shape, Variant};
use crate::view::list;
use crate::wrappers::{self, Argument};

/// As a pattern or an expression, with `field(i)` for its i-th part.
pub fn source(variant: &Variant, field: impl Fn(usize) -> String) -> String {
    let all: String = (0..variant.fields.len()).map(|i| field(i) + ", ").collect();
    format!("({all})")
}

/// The argument `i`, a tuple of this part alone.
pub fn argument_of_one(i: usize, part: &Shape) -> Argument {
    let of = wrappers::argument(i, part);
    Argument { passed: format!("({},)", of.passed), ..of }
}

/// The type in the view. Blood has no tuple of one part: it gets the part.
pub fn json(parts: impl Iterator<Item = String>) -> String {
    let parts: Vec<_> = parts.collect();
    if let [part] = parts.as_slice() {
        return part.clone();
    }
    format!(r#"{{"kind": "tuple", "parts": {}}}"#, list(parts.into_iter()))
}
