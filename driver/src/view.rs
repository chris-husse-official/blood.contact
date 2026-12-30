//! The view: the JSON file that tells Blood what the library holds.

use crate::subset::{Crate, Field, Function, PlainKind, Shape, Variant};

pub fn json(krate: &Crate, library_digest: &str) -> String {
    format!(
        "{{\n\"schema_version\": 1,\n\"crate\": {},\n\"target\": {},\n\"lib_digest\": {},\n\"types\": {},\n\"functions\": {}\n}}\n",
        string(&krate.name),
        string(&krate.target),
        string(library_digest),
        lines(krate.types.iter().map(definition)),
        lines(krate.functions.iter().map(function)),
    )
}

fn definition(shape: &Shape) -> String {
    match shape {
        Shape::Object(object) => format!(
            r#"{{"name": {}, "kind": "object", "size": {}, "drop": {}}}"#,
            string(&object.name),
            object.size,
            string(&object.drop_symbol)
        ),
        Shape::Plain(plain) => match &plain.kind {
            PlainKind::Struct(name) => {
                let fields = list(plain.variants[0].fields.iter().map(field));
                format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}}}"#, string(name))
            }
            PlainKind::Enum(name) => {
                let variant = |v: &Variant| {
                    format!(
                        r#"{{"name": {}, "fields": {}}}"#,
                        string(&v.name),
                        list(v.fields.iter().map(field))
                    )
                };
                let variants = list(plain.variants.iter().map(variant));
                format!(r#"{{"name": {}, "kind": "enum", "variants": {variants}}}"#, string(name))
            }
            PlainKind::Unit | PlainKind::Option => unreachable!("not defined by the crate"),
        },
        _ => unreachable!("not a definition"),
    }
}

fn function(f: &Function) -> String {
    let parameter = |(name, shape): &(String, Shape)| named_type(name, shape);
    format!(
        r#"{{"owner": {}, "name": {}, "symbol": {}, "params": {}, "result": {}, "error": {}, "borrows": {}}}"#,
        optional(f.owner.as_deref().map(string)),
        string(&f.name),
        string(&f.symbol),
        list(f.parameters.iter().map(parameter)),
        type_use(&f.result),
        optional(f.error.as_ref().map(type_use)),
        optional(f.borrows.map(|i| i.to_string())),
    )
}

fn field(field: &Field) -> String {
    named_type(&field.name, &field.shape)
}

fn named_type(name: &str, shape: &Shape) -> String {
    format!(r#"{{"name": {}, "type": {}}}"#, string(name), type_use(shape))
}

/// A type where it is used: the types of the crate appear by name.
fn type_use(shape: &Shape) -> String {
    let named = |name: &str| format!(r#"{{"kind": "named", "name": {}}}"#, string(name));
    match shape {
        Shape::Scalar(name) => format!(r#"{{"kind": "{name}"}}"#),
        Shape::Str => r#"{"kind": "str"}"#.into(),
        Shape::Slice { mutable, element } => {
            format!(r#"{{"kind": "slice", "mut": {mutable}, "of": {}}}"#, type_use(element))
        }
        Shape::Ref { mutable, to } => {
            format!(r#"{{"kind": "ref", "mut": {mutable}, "to": {}}}"#, type_use(to))
        }
        Shape::Object(object) => named(&object.name),
        Shape::Plain(plain) => match &plain.kind {
            PlainKind::Unit => r#"{"kind": "unit"}"#.into(),
            PlainKind::Option => {
                format!(r#"{{"kind": "option", "of": {}}}"#, type_use(&plain.variants[1].fields[0].shape))
            }
            PlainKind::Struct(name) | PlainKind::Enum(name) => named(name),
        },
    }
}

fn optional(json: Option<String>) -> String {
    json.unwrap_or("null".into())
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

/// A list with one item per line.
fn lines(items: impl Iterator<Item = String>) -> String {
    format!("[\n{}\n]", items.collect::<Vec<_>>().join(",\n"))
}

/// Everything written here is an identifier, a target name or a digest, except that `--target` can name
/// a file.
fn string(text: &str) -> String {
    let mut json = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => json.extend(['\\', c]),
            c if c.is_control() => json += &format!("\\u{:04x}", c as u32),
            c => json.push(c),
        }
    }
    json + "\""
}
