//! Its code in the wrappers, and its part of the view. How its fields become words is in `encode/fields.rs`.

use crate::subset::{Plain, Variant};
use crate::view::{Own, field, list, name_of, variant};

/// The crate may say that there are more variants to come, and then rustc wants to hear about them.
pub const REST: &str = "#[allow(unreachable_patterns)] _ => rt::unreachable!() ";

/// The type in the view. Blood puts it into the enum's own type.
pub fn json(name: &str, plain: &Plain, own: Own<'_>) -> String {
    let of = |v: &Variant| variant(&v.name, list(v.fields.iter().map(|f| field(f, own))));
    format!(
        r#"{{"kind": "parts", "name": {}, "variants": {}}}"#,
        name_of(name),
        list(plain.variants.iter().map(of))
    )
}
