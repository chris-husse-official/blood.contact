//! Its code in the wrappers, and its part of the view. How its parts become words, and come back, is in `encode/fields.rs`.

use crate::subset::Variant;
use crate::view::list;

/// As a pattern or an expression, with `field(i)` for its i-th part.
pub fn source(variant: &Variant, field: impl Fn(usize) -> String) -> String {
    let all: String = (0..variant.fields.len()).map(|i| field(i) + ", ").collect();
    format!("({all})")
}

/// The type in the view.
pub fn json(parts: impl Iterator<Item = String>) -> String {
    format!(r#"{{"kind": "tuple", "parts": {}}}"#, list(parts))
}
