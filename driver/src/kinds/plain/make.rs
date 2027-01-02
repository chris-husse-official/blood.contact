//! Its code in the wrappers, and its part of the view. How its fields become words, and come back, is in
//! `encode/fields.rs`: tuples and others do the same.

use crate::encode::{encode as encode_any, fields};
use crate::subset::{Crate, Plain, PlainKind, Shape, Variant};
use crate::view::{Own, field, key_mark, list, string, variant};

/// A variant as a pattern or an expression, with `field(i)` for its i-th field. `Option` and the like are written so, too.
pub fn source(variant: &Variant, field: impl Fn(usize) -> String) -> String {
    let fields = variant.fields.iter().enumerate().map(|(i, f)| format!("{}: {}", f.ident, field(i)));
    format!("{} {{ {} }}", variant.path, fields.collect::<Vec<_>>().join(", "))
}

/// A `&` of what is plain or `Copy`, which crosses as a copy. `value` is the `&`. So are the fields that a pattern finds
/// behind it.
pub fn encode_copied(copied: &Shape, value: &str, at: usize, slots: &mut usize) -> String {
    match copied {
        Shape::Plain(plain) => {
            fields::encode(plain, value, at, slots, |f| Shape::Copied(Box::new(f.clone())))
        }
        copied => encode_any(copied, &format!("(*{value})"), at, slots),
    }
}

/// The type in the view.
pub fn definition(krate: &Crate, plain: &Plain, own: Own<'_>) -> String {
    match &plain.kind {
        PlainKind::Struct(name) => {
            let fields = list(plain.variants[0].fields.iter().map(|f| field(f, own)));
            let key = key_mark(krate, name);
            format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}{key}}}"#, string(own.plain(name)))
        }
        PlainKind::Enum(name) => {
            let of = |v: &Variant| variant(&v.name, list(v.fields.iter().map(|f| field(f, own))));
            let variants = list(plain.variants.iter().map(of));
            let key = key_mark(krate, name);
            format!(r#"{{"name": {}, "kind": "enum", "variants": {variants}{key}}}"#, string(own.plain(name)))
        }
        PlainKind::Unit
        | PlainKind::Option
        | PlainKind::Ordering
        | PlainKind::Bound
        | PlainKind::Tuple
        | PlainKind::Array
        | PlainKind::Several
        | PlainKind::Parts(_) => {
            unreachable!("not defined by the crate")
        }
    }
}

/// A `Bound` in the view, of what `of` is there.
pub fn json_of_bound(of: String) -> String {
    format!(r#"{{"kind": "bound", "of": {of}}}"#)
}
