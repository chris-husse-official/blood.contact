//! The view: the JSON file that tells Blood what the library holds. `cargo-blood` adds the `sources`,
//! because only cargo knows all of them, and their paths depend on where the view ends up.

use crate::borrows::Source;
use crate::closures::{Answer, Closure, Given, Kept};
use crate::erased::Parameter;
use crate::exact;
use crate::fail;
use crate::parcel;
use crate::subset::{
    Crate, Data, Definition, Field, Function, Nested, Object, PlainKind, Shape, Skipped, Start, Value,
    Variant,
};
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
        let release = string(&krate.release_symbol());
        let stack = krate.stack_symbol().map(|symbol| {
            format!(r#", "stack": {}, "margin": {}"#, string(&symbol), parcel::margin(&krate.data))
        });
        members.push(("stream", format!(r#"{{"release": {release}{}}}"#, stack.unwrap_or_default())));
    }
    members.extend(operations(krate).map(|value| ("operations", value)));
    members.extend(krate.serde.is_some().then(|| {
        let [shape, describe] = crate::wrappers::value_symbols(krate).map(|symbol| string(&symbol));
        ("values", format!(r#"{{"shape": {shape}, "describe": {describe}}}"#))
    }));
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

fn definition(krate: &Crate, shape: &Shape) -> String {
    let key_mark = |name: &str| {
        // As a key of a map in Blood, a type needs more than others.
        if krate.data.iter().any(|d| d.is_key && d.name == name) { r#", "key": true"# } else { "" }
    };
    match shape {
        Shape::Definition(Definition { name, is_enum, variants, .. }) => {
            let fields = |fields: &[(String, String, Data)]| {
                let one = |(name, _, data): &(String, String, Data)| {
                    format!(r#"{{"name": {}, "type": {}}}"#, string(name), data.json(&named))
                };
                list(fields.iter().map(one))
            };
            let recursive = krate.data.iter().any(|d| d.is_recursive && d.name == *name);
            let recursive = if recursive { r#", "recursive": true"# } else { "" };
            let key = format!(r#", "stream": true{recursive}{}"#, key_mark(name));
            if !is_enum {
                let fields = fields(&variants[0].fields);
                return format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}{key}}}"#, string(name));
            }
            let variants = variants
                .iter()
                .map(|v| format!(r#"{{"name": {}, "fields": {}}}"#, string(&v.name), fields(&v.fields)));
            format!(r#"{{"name": {}, "kind": "enum", "variants": {}{key}}}"#, string(name), list(variants))
        }
        Shape::Object(object) => {
            let Object { name, size, align, lifetimes, drop_symbol, send, sync, elements, .. } = object;
            let name = string(name);
            let lifetimes = match lifetimes {
                0 => String::new(),
                n => format!(r#", "lifetimes": {n}"#),
            };
            // Blood aligns to words by itself.
            let align = if *align > 8 { format!(r#", "align": {align}"#) } else { String::new() };
            let threads = format!(r#""send": {send}, "sync": {sync}{}"#, parameters(elements));
            match drop_symbol {
                Some(drop) => {
                    let drop = string(drop);
                    format!(
                        r#"{{"name": {name}, "kind": "object", "size": {size}{align}{lifetimes}, "drop": {drop}, {threads}}}"#
                    )
                }
                None => {
                    format!(r#"{{"name": {name}, "kind": "inline", "size": {size}{align}{lifetimes}, {threads}}}"#)
                }
            }
        }
        Shape::Plain(plain) => match &plain.kind {
            PlainKind::Struct(name) => {
                let fields = list(plain.variants[0].fields.iter().map(field));
                let key = key_mark(name);
                format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}{key}}}"#, string(name))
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
                let key = key_mark(name);
                format!(r#"{{"name": {}, "kind": "enum", "variants": {variants}{key}}}"#, string(name))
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
        },
        Shape::Message { name, .. } => format!(r#"{{"name": {}, "kind": "message"}}"#, string(name)),
        _ => unreachable!("not a definition"),
    }
}

/// Blood has words of its own for a copy of a value and for the end of an object, and lets nobody declare them.
fn name_in_blood(krate: &Crate, f: &Function) -> String {
    let is_object = |name: &String| {
        krate.types.iter().any(|t| matches!(t, Shape::Object(o) if o.drop_symbol.is_some() && o.name == *name))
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
    let awaited = f.awaited.as_ref().map(|awaited| {
        let start = awaited.start.as_ref().map(|Start { type_name, symbol, wait, lent, taken, .. }| {
            format!(
                r#"{{"type": {}, "symbol": {}, "wait": {}, "lent": {}, "taken": {}}}"#,
                string(type_name),
                string(symbol),
                string(wait),
                list(lent.iter().map(usize::to_string)),
                list(taken.iter().map(usize::to_string)),
            )
        });
        format!(r#", "async": {{"start": {}}}"#, optional(start))
    });
    format!(
        r#"{{"owner": {}, "name": {}, "symbol": {}, {}{}"params": {}, "result": {}, "error": {}, "borrows": {}{}{}}}"#,
        optional(f.owner.as_deref().map(string)),
        string(name),
        string(&f.symbol),
        f.lent_symbol.as_deref().map(|s| format!(r#""lent_symbol": {}, "#, string(s))).unwrap_or_default(),
        match f.generics.is_empty() {
            true => String::new(),
            false => format!(r#""generics": {}, "#, list(f.generics.iter().map(generic))),
        },
        list(f.parameters.iter().map(parameter)),
        type_use(&f.result),
        optional(f.error.as_ref().map(type_use)),
        optional((!f.borrows.is_empty()).then(|| list(f.borrows.iter().map(|s| list(s.iter().map(source)))))),
        parameters(&f.elements),
        awaited.unwrap_or_default(),
    )
}

/// The type parameters that Blood gives, if there are some, and what each needs.
fn parameters(elements: &[Parameter]) -> String {
    let one = |p: &Parameter| {
        format!(
            r#"{{"name": {}, "needs": {}{}}}"#,
            string(&p.name),
            list(p.needs.iter().map(|need| string(need))),
            if p.is_exact { r#", "exact": true"# } else { "" }
        )
    };
    match elements {
        [] => String::new(),
        all => format!(r#", "elements": {}"#, list(all.iter().map(one))),
    }
}

fn generic(value: &Value) -> String {
    let Value { name, write, read, .. } = value;
    format!(r#"{{"name": {}, "write": {write}, "read": {read}}}"#, string(name))
}

/// The parameter that lends, or whose own borrow is passed on: then `lifetime` says which of its lifetimes.
fn source(source: &Source) -> String {
    let lifetime = source.lifetime.map(|n| format!(r#", "lifetime": {n}"#)).unwrap_or_default();
    format!(r#"{{"param": {}{lifetime}}}"#, source.parameter)
}

/// What works for every operation that Blood has started.
fn operations(krate: &Crate) -> Option<String> {
    let start = |f: &Function| f.awaited.as_ref().is_some_and(|awaited| awaited.start.is_some());
    krate.functions.iter().any(start).then(|| {
        let symbols = crate::operations::shared_symbols(krate);
        let one = |(name, symbol): (&str, &String)| format!(r#""{name}": {}"#, string(symbol));
        let all: Vec<_> = crate::operations::SHARED.into_iter().zip(&symbols).map(one).collect();
        format!("{{{}}}", all.join(", "))
    })
}

fn skipped(s: &Skipped) -> String {
    format!(r#"{{"item": {}, "reason": {}}}"#, string(&s.item), string(&s.reason))
}

fn field(field: &Field) -> String {
    named_type(&field.name, &field.shape)
}

fn named_type(name: &str, shape: &Shape) -> String {
    format!(r#"{{"name": {}, "type": {}}}"#, string(name), type_use(shape))
}

fn named(name: &str) -> String {
    format!(r#"{{"kind": "named", "name": {}}}"#, string(name))
}

/// A type where it is used: the types of the crate appear by name.
fn type_use(shape: &Shape) -> String {
    match shape {
        Shape::Nested(Nested { data, .. }) => format!(r#"{{"kind": "stream", "of": {}}}"#, data.json(&named)),
        Shape::Definition(_) => unreachable!("no use of a type"),
        Shape::Closure(closure) => closure_use(closure),
        Shape::Scalar(name) => format!(r#"{{"kind": "{name}"}}"#),
        Shape::Str => r#"{"kind": "str"}"#.into(),
        Shape::Slice { mutable, element } => {
            format!(r#"{{"kind": "slice", "mut": {mutable}, "of": {}}}"#, type_use(element))
        }
        Shape::Ref { mutable, to } => {
            format!(r#"{{"kind": "ref", "mut": {mutable}, "to": {}}}"#, type_use(to))
        }
        Shape::Copied(shape) | Shape::Cow(shape) => type_use(shape),
        Shape::Value { of, list: false, .. } => format!(r#"{{"kind": "value", "of": {of}}}"#),
        Shape::Value { of, list: true, .. } => format!(r#"{{"kind": "value", "of": {of}, "list": true}}"#),
        Shape::String => r#"{"kind": "string"}"#.into(),
        Shape::Vec(element) => format!(r#"{{"kind": "vec", "of": {}}}"#, type_use(&Shape::Scalar(element))),
        Shape::Message { name, .. } => named(name),
        Shape::Object(object) if !object.of.is_empty() => {
            let of = list(object.of.iter().map(|name| string(name)));
            format!(r#"{{"kind": "named", "name": {}, "of": {of}}}"#, string(&object.name))
        }
        Shape::Object(object) => named(&object.name),
        Shape::Values { name, .. } => format!(r#"{{"kind": "values", "name": {}}}"#, string(name)),
        Shape::Rows(row) => format!(r#"{{"kind": "rows", "of": {}}}"#, type_use(row)),
        Shape::Element { name, .. } => format!(r#"{{"kind": "element", "name": {}}}"#, string(name)),
        Shape::Plain(plain) => match &plain.kind {
            PlainKind::Unit => r#"{"kind": "unit"}"#.into(),
            PlainKind::Ordering => r#"{"kind": "ordering"}"#.into(),
            PlainKind::Option => {
                format!(r#"{{"kind": "option", "of": {}}}"#, type_use(&plain.variants[1].fields[0].shape))
            }
            PlainKind::Bound => {
                format!(r#"{{"kind": "bound", "of": {}}}"#, type_use(&plain.variants[0].fields[0].shape))
            }
            PlainKind::Struct(name) | PlainKind::Enum(name) => named(name),
            PlainKind::Tuple => {
                let parts = plain.variants[0].fields.iter().map(|part| type_use(&part.shape));
                format!(r#"{{"kind": "tuple", "parts": {}}}"#, list(parts))
            }
            // Blood has no array of what it cannot copy.
            PlainKind::Several => match &plain.variants[0].fields[..] {
                [] => r#"{"kind": "unit"}"#.into(),
                [one] => type_use(&one.shape),
                parts => format!(r#"{{"kind": "tuple", "parts": {}}}"#, list(parts.iter().map(|part| type_use(&part.shape)))),
            },
            PlainKind::Parts(name) => {
                let variant = |v: &Variant| {
                    let fields = list(v.fields.iter().map(field));
                    format!(r#"{{"name": {}, "fields": {fields}}}"#, string(&v.name))
                };
                format!(
                    r#"{{"kind": "parts", "name": {}, "variants": {}}}"#,
                    string(name),
                    list(plain.variants.iter().map(variant))
                )
            }
            PlainKind::Array => {
                let elements = &plain.variants[0].fields;
                format!(
                    r#"{{"kind": "array", "of": {}, "len": {}}}"#,
                    type_use(&elements[0].shape),
                    elements.len()
                )
            }
        },
    }
}

/// `take` and `put` name the helpers that move a value to Blood and to Rust.
fn closure_use(Closure { kind, kept, parameters, result, error, .. }: &Closure) -> String {
    let helper = |key: &str, symbol: Option<&String>| {
        symbol.map(|symbol| format!(r#", "{key}": {}"#, string(symbol))).unwrap_or_default()
    };
    let given = |Given { shape, changed, taken }: &Given| {
        let of = type_use(shape);
        let of =
            if changed.is_some() { format!(r#"{{"kind": "ref", "mut": true, "to": {of}}}"#) } else { of };
        let put = helper("put", changed.as_ref().map(|c| &c.symbol));
        format!(r#"{{"type": {of}{}{put}}}"#, helper("take", taken.as_ref()))
    };
    let answer = |Answer { shape, put, in_room }: &Answer| {
        let put = helper("put", put.as_ref().map(|p| &p.symbol));
        let room = if *in_room { r#", "room": true"# } else { "" };
        format!(r#"{{"type": {}{put}{room}}}"#, type_use(shape))
    };
    let kept = kept.map(|Kept { send, sync, .. }| format!(r#""kept": {{"send": {send}, "sync": {sync}}}, "#));
    format!(
        r#"{{"kind": "closure", "call": "{}", {}"params": {}, "result": {}, "error": {}}}"#,
        kind.name(),
        kept.unwrap_or_default(),
        list(parameters.iter().map(given)),
        answer(result),
        optional(error.as_ref().map(answer)),
    )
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
