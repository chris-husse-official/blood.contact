//! Its code in the wrappers, and its part of the view. How its fields become words, and come back, is in
//! `encode/fields.rs`: tuples and others do the same.

use crate::encode::{encode as encode_any, fields};
use crate::subset::{Crate, Plain, PlainKind, Shape, Variant};
use crate::kinds::outcome::make as outcome;
use crate::view::{Own, field, key_mark, list, name_of, variant};

/// A variant as a pattern or an expression, with `field(i)` for its i-th field. `Option` and the like are written so, too.
pub fn source(variant: &Variant, field: impl Fn(usize) -> String) -> String {
    let fields = variant.fields.iter().enumerate().map(|(i, f)| format!("{}: {}", f.ident, field(i)));
    format!("{} {{ {} }}", variant.path, fields.collect::<Vec<_>>().join(", "))
}

/// A `&` of what is plain or `Copy`, which crosses as a copy. `value` is the `&`. So are the fields that a pattern finds
/// behind it.
pub fn encode_copied(copied: &Shape, value: &str, at: usize, slots: &mut usize) -> String {
    match copied {
        // Each field is copied out of it, or there is no value, which a `&` does not say.
        Shape::Plain(plain) if plain.is_packed || plain.variants.is_empty() => fields::encode(plain, &format!("(*{value})"), at, slots, Shape::clone),
        Shape::Plain(plain) => {
            fields::encode(plain, value, at, slots, |f| Shape::Copied(Box::new(f.clone())))
        }
        // Blood gets a buffer of its own.
        Shape::String | Shape::Vec(_) | Shape::Cow(_) => {
            encode_any(copied, &format!("rt::borrow::ToOwned::to_owned(&*{value})"), at, slots)
        }
        copied => encode_any(copied, &format!("(*{value})"), at, slots),
    }
}

/// The type in the view.
pub fn definition(krate: &Crate, plain: &Plain, own: Own<'_>) -> String {
    match &plain.kind {
        PlainKind::Struct(name) => {
            let fields = list(plain.variants[0].fields.iter().map(|f| field(f, own)));
            let more = format!("{}{}", key_mark(krate, name), elements(plain));
            format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}{more}}}"#, name_of(own.plain(name)))
        }
        PlainKind::Enum(name) => {
            let more = format!("{}{}", key_mark(krate, name), elements(plain));
            format!(r#"{{"name": {}, "kind": "enum", "variants": {}{more}}}"#, name_of(own.plain(name)), variants(plain, own))
        }
        PlainKind::Unit
        | PlainKind::Never
        | PlainKind::Option
        | PlainKind::Ordering
        | PlainKind::Bound
        | PlainKind::Range
        | PlainKind::RangeInclusive
        | PlainKind::Tuple
        | PlainKind::Array
        | PlainKind::Several
        | PlainKind::Outcome
        | PlainKind::Boxed
        | PlainKind::Parts(_) => {
            unreachable!("not defined by the crate")
        }
    }
}

/// Its type parameters, if it has some. They need nothing: what Rust does with the values, the function says that has them.
fn elements(plain: &Plain) -> String {
    let one = |name: &String| format!(r#"{{"name": {}, "needs": []}}"#, name_of(name));
    match plain.of.as_slice() {
        [] => String::new(),
        all => format!(r#", "elements": {}"#, list(all.iter().map(one))),
    }
}

fn variants(plain: &Plain, own: Own<'_>) -> String {
    list(plain.variants.iter().map(|v| variant(&v.name, list(v.fields.iter().map(|f| field(f, own))))))
}

/// A generic one where it is used in the view: also what it holds there. A struct has one variant without a name.
pub fn json_filled(name: &str, plain: &Plain, own: Own<'_>) -> String {
    let variants = match plain.kind {
        PlainKind::Struct(_) => format!(r#""fields": {}"#, list(plain.variants[0].fields.iter().map(|f| field(f, own)))),
        _ => format!(r#""variants": {}"#, variants(plain, own)),
    };
    let of = list(plain.of.iter().map(|name| name_of(name)));
    format!(r#"{{"kind": "filled", {}, "of": {of}, {variants}}}"#, own.members(name))
}

/// A `Bound` in the view, of what `of` is there.
pub fn json_of_outcome(parts: impl Iterator<Item = String>) -> String {
    let [ok, error] = <[String; 2]>::try_from(parts.collect::<Vec<_>>()).expect("two variants");
    outcome::json(ok, error)
}

pub fn json_of_bound(of: String) -> String {
    format!(r#"{{"kind": "bound", "of": {of}}}"#)
}
