//! The view: the JSON file that tells Blood what the library holds. `cargo-blood` adds the `sources`,
//! because only cargo knows all of them, and their paths depend on where the view ends up.

use crate::borrows::Source;
use crate::fail;
use crate::kinds::{
    array::make as array, closure::view as closure, data::make as data, element::make as element,
    exact::make as exact, object::make as object, operation::view as operation, option::make as option,
    outcome::make as outcome, parts::make as parts, plain::make as plain_type, rows::make as rows,
    scalar::make as scalar, serde::make as serde, slice::make as slice, text::make as text,
    tuple::make as tuple,
};
use crate::parcel;
use crate::subset::{Crate, Data, Field, Function, Plain, PlainKind, Shape, Skipped};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

pub fn json(krate: &Crate, library_digest: &str) -> String {
    let rustc = rustc_interface::util::rustc_version_str().expect("a released rustc has a version");
    let mut members = vec![
        ("schema_version", "8".into()),
        ("crate", string(&krate.name)),
        ("rustc", string(&format!("rustc {rustc}"))),
        ("target", string(&krate.target)),
        // `cargo-blood` looks for this line.
        ("lib_digest", string(library_digest)),
        ("types", lines(krate.types.iter().map(|shape| definition(krate, shape)))),
        ("functions", lines(krate.functions.iter().map(|f| function(f, &name_in_blood(krate, f))))),
        ("skipped", lines(krate.skipped.iter().map(skipped))),
    ];
    if !krate.helpers.is_empty() {
        members.push(("helpers", lines(krate.helpers.iter().map(|f| function(f, &f.name)))));
    }
    if !krate.exact.is_empty() {
        members.push(("exact", exact::json(&krate.exact)));
    }
    if krate.uses_streams() {
        members.push(("stream", parcel::shared_json(krate)));
    }
    members.extend(operation::shared(krate).map(|value| ("operations", value)));
    members.extend(krate.serde.is_some().then(|| ("values", serde::shared_json(krate))));
    let members: Vec<_> = members.iter().map(|(key, value)| format!("\"{key}\": {value}")).collect();
    format!("{{\n{}\n}}\n", members.join(",\n"))
}

/// The `sources` of a view in `directory`. `files` holds each file and its digest in turn. All paths are
/// absolute, without links to directories.
pub fn sources(directory: &Path, files: &[OsString]) -> String {
    let pairs = files.chunks_exact(2);
    let mut sources: Vec<_> =
        pairs.map(|p| (relative(directory, Path::new(&p[0])), p[1].to_string_lossy().into_owned())).collect();
    sources.sort();
    let source = |(path, digest): &(String, String)| {
        format!(r#"{{"path": {}, "digest": {}}}"#, string(path), string(digest))
    };
    lines(sources.iter().map(source))
}

fn relative(directory: &Path, file: &Path) -> String {
    let shared = directory.components().zip(file.components()).take_while(|(a, b)| a == b).count();
    let up = directory.components().skip(shared).map(|_| Component::ParentDir);
    let path: PathBuf = up.chain(file.components().skip(shared)).collect();
    path.into_os_string().into_string().unwrap_or_else(|p| {
        fail(&format!("the name of a source file is not UTF-8, so the view cannot hold it: {}", p.display()))
    })
}

/// A type that the crate defines.
fn definition(krate: &Crate, shape: &Shape) -> String {
    match shape {
        Shape::Definition(definition) => data::definition(krate, definition),
        Shape::Object(object) => object::definition(object),
        Shape::Plain(plain) => plain_type::definition(krate, plain),
        Shape::Message { name, .. } => outcome::definition(name),
        Shape::Scalar(_)
        | Shape::Str
        | Shape::Slice { .. }
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Element { .. }
        | Shape::Values { .. }
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Closure(_) => unreachable!("not a definition"),
    }
}

/// As a key of a map in Blood, a type needs more than others.
pub fn key_mark(krate: &Crate, name: &str) -> &'static str {
    if krate.data.iter().any(|d| d.is_key && d.name == name) { r#", "key": true"# } else { "" }
}

/// Blood has words of its own for a copy of a value and for the end of an object, and lets nobody declare them.
fn name_in_blood(krate: &Crate, f: &Function) -> String {
    let is_object = |name: &String| {
        krate
            .types
            .iter()
            .any(|t| matches!(t, Shape::Object(o) if o.drop_symbol.is_some() && o.name == *name))
    };
    let is_taken = match f.name.as_str() {
        "copy" | "clone" => true,
        "release" => f.owner.as_ref().is_some_and(is_object),
        _ => false,
    };
    if is_taken { format!("{}_", f.name) } else { f.name.clone() }
}

fn function(f: &Function, name: &str) -> String {
    let parameter = |(name, shape): &(String, Shape)| named_type(name, shape);
    format!(
        r#"{{"owner": {}, "name": {}, "symbol": {}, {}{}"params": {}, "result": {}, "error": {}, "borrows": {}{}{}}}"#,
        optional(f.owner.as_deref().map(string)),
        string(name),
        string(&f.symbol),
        f.lent_symbol.as_deref().map(|s| format!(r#""lent_symbol": {}, "#, string(s))).unwrap_or_default(),
        match f.generics.is_empty() {
            true => String::new(),
            false => format!(r#""generics": {}, "#, list(f.generics.iter().map(serde::parameter_json))),
        },
        list(f.parameters.iter().map(parameter)),
        type_use(&f.result),
        optional(f.error.as_ref().map(type_use)),
        optional((!f.borrows.is_empty()).then(|| list(f.borrows.iter().map(|s| list(s.iter().map(source)))))),
        element::parameters_json(&f.elements),
        operation::awaited(f),
    )
}

/// The parameter that lends, or whose own borrow is passed on: then `lifetime` says which of its lifetimes.
fn source(source: &Source) -> String {
    let lifetime = source.lifetime.map(|n| format!(r#", "lifetime": {n}"#)).unwrap_or_default();
    format!(r#"{{"param": {}{lifetime}}}"#, source.parameter)
}

fn skipped(s: &Skipped) -> String {
    format!(r#"{{"item": {}, "reason": {}}}"#, string(&s.item), string(&s.reason))
}

pub fn field(field: &Field) -> String {
    named_type(&field.name, &field.shape)
}

fn named_type(name: &str, shape: &Shape) -> String {
    format!(r#"{{"name": {}, "type": {}}}"#, string(name), type_use(shape))
}

pub fn named(name: &str) -> String {
    format!(r#"{{"kind": "named", "name": {}}}"#, string(name))
}

/// A variant of an enum, with the list of its fields.
pub fn variant(name: &str, fields: String) -> String {
    format!(r#"{{"name": {}, "fields": {fields}}}"#, string(name))
}

/// A type where it is used: the types of the crate appear by name.
pub fn type_use(shape: &Shape) -> String {
    match shape {
        Shape::Scalar(name) => scalar::json(name),
        Shape::Str => text::json_lent(),
        Shape::String => text::json(),
        Shape::Slice { mutable, element } => slice::json(*mutable, type_use(element)),
        Shape::Vec(of) => slice::json_of_numbers(scalar::json(of)),
        Shape::Values { name, .. } => slice::json_of_values(name),
        Shape::Plain(plain) => plain_use(plain),
        Shape::Object(object) => object::json(object),
        Shape::Element { name, .. } => element::json(name),
        Shape::Rows(row) => rows::json(type_use(row)),
        Shape::Value { of, list, .. } => serde::json(*of, *list),
        Shape::Nested(nested) => data::json(nested),
        Shape::Closure(closure) => closure::json(closure),
        Shape::Message { name, .. } => named(name),
        Shape::Ref { mutable, to } => ref_to(*mutable, type_use(to)),
        Shape::Copied(shape) | Shape::Cow(shape) => type_use(shape),
        Shape::Definition(_) => unreachable!("no use of a type"),
    }
}

fn plain_use(plain: &Plain) -> String {
    match &plain.kind {
        PlainKind::Unit => scalar::json("unit"),
        PlainKind::Ordering => scalar::json("ordering"),
        PlainKind::Option => option::json(type_use(&plain.variants[1].fields[0].shape)),
        PlainKind::Bound => plain_type::json_of_bound(type_use(&plain.variants[0].fields[0].shape)),
        PlainKind::Struct(name) | PlainKind::Enum(name) => named(name),
        PlainKind::Tuple => tuple::json(plain.variants[0].fields.iter().map(|part| type_use(&part.shape))),
        PlainKind::Several => array::json_of_several(&plain.variants[0].fields),
        PlainKind::Parts(name) => parts::json(name, plain),
        PlainKind::Array => {
            let elements = &plain.variants[0].fields;
            array::json(type_use(&elements[0].shape), elements.len())
        }
    }
}

/// A type inside of what crosses as a stream.
pub fn data_use(data: &Data) -> String {
    match data {
        Data::Unit => scalar::json("unit"),
        Data::Scalar(name) => scalar::json(name),
        Data::String => text::json(),
        Data::List { of, flat } => data::json_of_list(data_use(of), *flat),
        Data::Boxed(of) => data::json_of_box(data_use(of)),
        Data::Option(some) => option::json(data_use(some)),
        Data::Result(ok, error) => outcome::json(data_use(ok), data_use(error)),
        Data::Tuple(parts) => tuple::json(parts.iter().map(data_use)),
        Data::Array(of, len) => array::json(data_use(of), len),
        Data::Map { key, value, sorted } => data::json_of_map(data_use(key), data_use(value), *sorted),
        Data::Set { of, sorted } => data::json_of_set(data_use(of), *sorted),
        Data::Named(name) => named(name),
    }
}

/// A `&` or a `&mut`, of what `to` is there.
pub fn ref_to(mutable: bool, to: String) -> String {
    format!(r#"{{"kind": "ref", "mut": {mutable}, "to": {to}}}"#)
}

pub fn optional(json: Option<String>) -> String {
    json.unwrap_or("null".into())
}

pub fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

/// A list with one item per line.
fn lines(items: impl Iterator<Item = String>) -> String {
    format!("[\n{}\n]", items.collect::<Vec<_>>().join(",\n"))
}

pub fn string(text: &str) -> String {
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
