//! The view: the JSON file that tells Blood what the library holds. `cargo-blood` adds the `sources`,
//! because only cargo knows all of them, and their paths depend on where the view ends up.

use crate::borrows::{Keep, Source};
use crate::fail;
pub use crate::json::quoted as string;
use crate::kinds::{
    array::make as array, closure::view as closure, data::make as data, element::make as element,
    exact::make as exact, object::make as object, operation::view as operation, option::make as option,
    outcome::make as outcome, own_trait::make as own_trait, parts::make as parts, plain::make as plain_type, rows::make as rows,
    scalar::make as scalar, os_text::make as os_text, serde::make as serde, slice::make as slice, text::make as text,
    tuple::make as tuple,
};
use crate::parcel;
use crate::subset::names::in_ascii;
use crate::subset::{Crate, Data, Field, Function, Plain, PlainKind, Shape, Skipped};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// The crate that a view is for, as its names begin with it in an import: `geom.`. Empty for a bridge, whose names have none.
#[derive(Clone, Copy)]
pub struct Own<'a>(&'a str);

impl Own<'_> {
    pub fn is_bridge(&self) -> bool {
        self.0.is_empty()
    }

    /// The name in the view of the crate that has it.
    pub fn plain<'n>(&self, name: &'n str) -> &'n str {
        if self.0.is_empty() { name } else { name.split_once('.').expect("its crate is in front").1 }
    }

    /// A type where it is used. One of another crate says so.
    pub fn named(&self, name: &str) -> String {
        format!(r#"{{"kind": "named", {}}}"#, self.members(name))
    }

    pub fn members(&self, name: &str) -> String {
        let other = name.split_once('.').filter(|_| !self.0.is_empty() && !name.starts_with(self.0));
        let other = other.map(|(krate, _)| format!(r#""crate": {}, "#, string(krate))).unwrap_or_default();
        format!(r#"{other}"name": {}"#, name_of(self.plain(name)))
    }
}

pub fn json(krate: &Crate, library_digest: &str) -> String {
    of_crate(krate, &krate.name, Own(""), library_digest)
}

/// The view of the crate `name` of an import: see [`Crate::only`].
pub fn of_one(krate: &Crate, name: &str, library_digest: &str) -> String {
    of_crate(krate, name, Own(&format!("{name}.")), library_digest)
}

fn of_crate(krate: &Crate, name: &str, own: Own<'_>, library_digest: &str) -> String {
    let rustc = rustc_interface::util::rustc_version_str().expect("a released rustc has a version");
    let mut members = vec![
        ("schema_version", "33".into()),
        ("crate", string(name)),
        ("rustc", string(&format!("rustc {rustc}"))),
        ("target", string(&krate.target)),
        // `cargo-blood` looks for this line.
        ("lib_digest", string(library_digest)),
        ("types", lines(krate.types.iter().map(|shape| definition(krate, shape, own)))),
        ("functions", lines(krate.functions.iter().map(|f| function(f, &name_in_blood(krate, f), own)))),
        ("skipped", lines(krate.skipped.iter().map(|one| skipped(one, own)))),
    ];
    if !krate.helpers.is_empty() {
        members.push(("helpers", lines(krate.helpers.iter().map(|f| function(f, &f.name, own)))));
    }
    if !krate.exact.is_empty() {
        members.push(("exact", exact::json(&krate.exact)));
    }
    if krate.apart.is_some() && krate.is_generic() {
        members.push(("apart", string(&krate.number_symbol())));
    }
    if !krate.own_traits.is_empty() {
        members.push(("traits", lines(krate.own_traits.iter().map(|of| own_trait::json(of, own)))));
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
fn definition(krate: &Crate, shape: &Shape, own: Own<'_>) -> String {
    match shape {
        Shape::Definition(definition) => data::definition(krate, definition, own),
        Shape::Object(object) => object::definition(object, own),
        Shape::Plain(plain) => plain_type::definition(krate, plain, own),
        Shape::Message { name, .. } => outcome::definition(own.plain(name)),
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

fn function(f: &Function, name: &str, own: Own<'_>) -> String {
    let parameter = |(name, shape): &(String, Shape)| {
        format!(r#"{{"name": {}, "type": {}{}}}"#, name_of(name), type_use(shape, own), element::like_json(shape))
    };
    // Only the name of a free function says where it is. That of a helper is no path.
    let (module, name) = match &f.owner {
        None if name.contains('.') => own.plain(name).rsplit_once('.').unwrap_or(("", own.plain(name))),
        _ => ("", name),
    };
    let module = if module.is_empty() { String::new() } else { format!(r#""module": {}, "#, name_of(module)) };
    format!(
        r#"{{"owner": {}, {module}"name": {}, "symbol": {}, {}{}"params": {}, "result": {}, "error": {}, "borrows": {}{}{}{}{}}}"#,
        optional(f.owner.as_deref().map(|owner| name_of(own.plain(owner)))),
        name_of(name),
        string(&f.symbol),
        f.lent_symbol.as_deref().map(|s| format!(r#""lent_symbol": {}, "#, string(s))).unwrap_or_default(),
        match f.generics.is_empty() {
            true => String::new(),
            false => format!(r#""generics": {}, "#, list(f.generics.iter().map(serde::parameter_json))),
        },
        list(f.parameters.iter().map(parameter)),
        type_use(&f.result, own),
        optional(f.error.as_ref().map(|error| type_use(error, own))),
        optional((!f.borrows.is_empty()).then(|| list(f.borrows.iter().map(|s| list(s.iter().map(source)))))),
        if f.keeps.is_empty() {
            String::new()
        } else {
            format!(r#", "keeps": {}"#, list(f.keeps.iter().map(keep)))
        },
        element::parameters_json(&f.elements),
        operation::awaited(f, own),
        if f.care.is_unsafe { r#", "unsafe": true"# } else { "" },
    )
}

/// The parameter that lends, or whose own borrow is passed on: then `lifetime` says which of its lifetimes.
fn source(source: &Source) -> String {
    let lifetime = source.lifetime.map(|n| format!(r#", "lifetime": {n}"#)).unwrap_or_default();
    format!(r#"{{"param": {}{lifetime}}}"#, source.parameter)
}

/// What a lifetime of an argument borrows from after the call, besides what it did before.
fn keep(keep: &Keep) -> String {
    let from = list(keep.from.iter().map(source));
    format!(r#"{{"param": {}, "lifetime": {}, "from": {from}}}"#, keep.parameter, keep.lifetime)
}

/// By its path in Rust, and what is there instead by its path in Blood.
fn skipped(s: &Skipped, own: Own<'_>) -> String {
    let item = if own.0.is_empty() { s.item.clone() } else { own.plain(&s.item).replace('.', "::") };
    let instead = s.instead.as_ref().map(|by| string(by.strip_prefix(own.0).unwrap_or(by)));
    let instead = instead.map(|by| format!(r#", "instead": {by}"#)).unwrap_or_default();
    format!(r#"{{"item": {}, "reason": {}{instead}}}"#, string(&item), string(&s.reason))
}

pub fn field(field: &Field, own: Own<'_>) -> String {
    named_type(&field.name, &field.shape, own)
}

fn named_type(name: &str, shape: &Shape, own: Own<'_>) -> String {
    format!(r#"{{"name": {}, "type": {}}}"#, name_of(name), type_use(shape, own))
}

/// A variant of an enum, with the list of its fields.
pub fn variant(name: &str, fields: String) -> String {
    format!(r#"{{"name": {}, "fields": {fields}}}"#, name_of(name))
}

/// A type where it is used: the types of the crate appear by name.
pub fn type_use(shape: &Shape, own: Own<'_>) -> String {
    match shape {
        Shape::Scalar(name) => scalar::json(name),
        Shape::Str => text::json_lent(),
        Shape::String => text::json(),
        Shape::Slice { mutable, element, .. } => slice::json(*mutable, element, type_use(element, own)),
        Shape::Vec(of) => slice::json_of_numbers(scalar::json(of)),
        Shape::Values { name, .. } => slice::json_of_values(name),
        Shape::Plain(plain) => plain_use(plain, own),
        Shape::Object(object) => object::json(object, own),
        Shape::Element { name, .. } => element::json(name),
        Shape::Rows(rows) => rows::json(type_use(&rows.of, own)),
        Shape::Value { of, list, .. } => serde::json(*of, *list),
        Shape::Nested(nested) => data::json(nested, own),
        Shape::Closure(closure) => closure::json(closure, own),
        Shape::Message { name, .. } => own.named(name),
        // Blood has the text itself, and gets another one back.
        Shape::Ref { mutable: true, to } if matches!(**to, Shape::Str) => ref_to(true, text::json()),
        Shape::Ref { mutable, to } => ref_to(*mutable, type_use(to, own)),
        Shape::Copied(shape) | Shape::Cow(shape) => type_use(shape, own),
        Shape::Definition(_) => unreachable!("no use of a type"),
    }
}

fn plain_use(plain: &Plain, own: Own<'_>) -> String {
    match &plain.kind {
        PlainKind::Unit | PlainKind::Never => scalar::json("unit"),
        PlainKind::Ordering => scalar::json("ordering"),
        PlainKind::Option => option::json(type_use(&plain.variants[1].fields[0].shape, own)),
        PlainKind::Outcome => plain_type::json_of_outcome(plain.shapes().map(|shape| type_use(shape, own))),
        // Blood has no use for the box.
        PlainKind::Boxed => type_use(&plain.variants[0].fields[0].shape, own),
        PlainKind::Bound => plain_type::json_of_bound(type_use(&plain.variants[0].fields[0].shape, own)),
        PlainKind::Struct(name) | PlainKind::Enum(name) => match plain.of.is_empty() {
            true => own.named(name),
            false => plain_type::json_filled(name, plain, own),
        },
        PlainKind::Tuple | PlainKind::Range | PlainKind::RangeInclusive => tuple::json(plain.variants[0].fields.iter().map(|part| type_use(&part.shape, own))),
        PlainKind::Several => array::json_of_several(&plain.variants[0].fields, own),
        PlainKind::Parts(name) => parts::json(name, plain, own),
        PlainKind::Array => {
            let elements = &plain.variants[0].fields;
            array::json(type_use(&elements[0].shape, own), elements.len())
        }
    }
}

/// A type inside of what crosses as a stream.
pub fn data_use(data: &Data, own: Own<'_>) -> String {
    match data {
        Data::Unit => scalar::json("unit"),
        Data::Scalar(name) => scalar::json(name),
        Data::String => text::json(),
        Data::OsPath => os_text::json(),
        Data::List { of, flat } => data::json_of_list(data_use(of, own), *flat),
        Data::Boxed(of) => data::json_of_box(data_use(of, own)),
        Data::Ordering => scalar::json("ordering"),
        Data::Bound(some) => plain_type::json_of_bound(data_use(some, own)),
        Data::Option(some) => option::json(data_use(some, own)),
        Data::Result(ok, error) => outcome::json(data_use(ok, own), data_use(error, own)),
        Data::Tuple(parts) => tuple::json(parts.iter().map(|part| data_use(part, own))),
        Data::Array(of, len) => array::json(data_use(of, own), len),
        Data::Listed(of, len) => array::json_of_listed(data_use(of, own), *len),
        Data::Map { key, value, sorted } => data::json_of_map(data_use(key, own), data_use(value, own), *sorted),
        Data::Set { of, sorted } => data::json_of_set(data_use(of, own), *sorted),
        Data::Named(name) => own.named(name),
        Data::Object { name, of, .. } => object::json_with(name, of, own),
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

/// A name of Rust's as Blood has it.
pub fn name_of(name: &str) -> String {
    string(&in_ascii(name))
}
