//! Its code in the wrappers, and its part of the view.

use crate::encode::put;
use crate::kinds::{known::make as known, os_text::make as os_text, object::streamed};
use crate::parcel;
use crate::subset::{Crate, Data, Definition, Foreign, Nested, Passed};
use crate::kinds::data::Held;
use crate::view::{Own, data_use, key_mark, list, name_of, variant};
use crate::wrappers::Argument;
use std::fmt::Write;

pub fn implement(of: &str, put: &str, get: &str, more: &str) -> String {
    implement_for("", of, put, get, more)
}

/// The same with the parameters `declared`, as `<const N: usize>`.
pub fn implement_for(declared: &str, of: &str, put: &str, get: &str, more: &str) -> String {
    format!(
        "
        impl{declared} Data for {of} {{
            fn put(&self, to: &mut Parcel) {{ {put} }}
            fn get(from: &mut Reader<'_>) -> Self {{ {get} }}{more}
        }}
"
    )
}

/// What a struct or an enum of the crate is in a stream.
pub fn implementation(definition: &Definition) -> String {
    let (mut put, mut get) = (String::new(), String::new());
    for (number, variant) in definition.variants.iter().enumerate() {
        let path = if definition.is_enum { format!("Self::{}", variant.ident) } else { "Self".into() };
        // `S { 0: x }` is also right for a tuple.
        let fields = |value: &dyn Fn(usize) -> String| {
            let fields = variant.fields.iter().enumerate();
            fields.map(|(i, (_, ident, _))| format!("{ident}: {}, ", value(i))).collect::<String>()
        };
        let pattern = format!("{path} {{ {}}}", fields(&|i| format!("f{i}")));
        let made = format!("{path} {{ {}}}", fields(&|_| "Data::get(from)".into()));
        let parts: String = (0..variant.fields.len()).map(|i| format!("Data::put(f{i}, to); ")).collect();
        if definition.is_enum {
            let _ = write!(put, "{pattern} => {{ to.word({number}); {parts}}} ");
            let _ = write!(get, "{number} => {made}, ");
        } else if definition.is_packed {
            for (_, ident, _) in &variant.fields {
                let _ = write!(put, "Data::put(&{{ self.{ident} }}, to); ");
            }
            get += &made;
        } else {
            let _ = write!(put, "let {pattern} = self; {parts}");
            get += &made;
        }
    }
    let checked =
        |of: &str| if definition.is_recursive { format!("check({of}.stack); ") } else { String::new() };
    if definition.is_enum {
        let open =
            if definition.is_open { "_ => rt::panic!(\"a variant that Blood does not know\") " } else { "" };
        // Without variants, a `&` of it is what rustc thinks there could be.
        let value = if definition.variants.is_empty() { "*self" } else { "self" };
        put = format!("match {value} {{ {put}{open}}}");
        get = format!("match from.word() {{ {get}_ => rt::panic!(\"Blood knows other variants\") }}");
    }
    let (put, get) = (checked("to") + &put, checked("from") + &get);
    let flat = if definition.is_flat {
        let field = |(_, ident, _): &(String, String, Data)| {
            format!(" && Data::is_valid(&raw const (*bytes).{ident})")
        };
        let checks: String = definition.variants[0].fields.iter().map(field).collect();
        format!(
            "
            fn put_all(list: &[Self], to: &mut Parcel) {{ to.block(list) }}
            fn get_all(from: &mut Reader<'_>) -> Vec<Self> {{ from.block() }}
            unsafe fn is_valid(bytes: *const Self) -> bool {{ unsafe {{ true{checks} }} }}"
        )
    } else {
        String::new()
    };
    implement(&definition.source, &put, &get, &flat)
}

/// The same for a type of another crate.
pub fn implementation_of_foreign(foreign: &Foreign) -> String {
    let (of, put, get) = match foreign {
        Foreign::Object { forms, words, moves, .. } => return streamed::implementation(forms, *words, *moves),
        Foreign::Known { source, name } => return known::implementation(source, name),
        Foreign::OsText { source, name } => return os_text::implementation(source, name),
        Foreign::Hasher { source, is_made } => {
            // No function takes a map without one: see `only_given`.
            let made = if *is_made { "rt::default::Default::default()" } else { "rt::unreachable!()" };
            return format!("\n        impl Hashes for {source} {{ fn made() -> Self {{ {made} }} }}\n");
        }
        Foreign::Map { source, key, value } => (
            source,
            format!("put_entries::<{key}, {value}>(rt::iter::IntoIterator::into_iter(self), to);"),
            format!("get_entries::<{key}, {value}, Self>(from)"),
        ),
        // A copy of what is shared goes into the stream, and one that nobody shares comes out.
        Foreign::Shared { source, held } => {
            let (put, get) = match held {
                Held::Value => ("Data::put(&**self, to);", "Self::new(Data::get(from))"),
                Held::Text => ("to.text(self);", "Self::from(from.text())"),
                Held::List => ("to.all(self);", "Self::from(Data::get_all(from))"),
            };
            (source, put.into(), get.into())
        }
        Foreign::StandIn { source, by, is_made } => (
            source,
            format!("<{by} as Data>::put(&<{by} as rt::convert::From<&Self>>::from(self), to);"),
            if *is_made {
                format!("<Self as rt::convert::From<{by}>>::from(Data::get(from))")
            } else {
                // No function takes one: see `only_given`.
                "let _ = from; rt::unreachable!()".into()
            },
        ),
    };
    implement(of, &put, &get, "")
}

pub const WORDS: usize = parcel::WORDS;

pub fn encode(nested: &Nested, value: &str, at: usize) -> String {
    let value = match nested.passed {
        Passed::AsSlice => format!("stream::Lent(&{value}[..])"),
        Passed::ByRef => format!("stream::Lent(&*{value})"),
        Passed::AsDeref => format!("rt::borrow::ToOwned::to_owned({value})"),
        Passed::AsOptionalDeref => format!("{value}.map(rt::borrow::ToOwned::to_owned)"),
        // The last two are for parameters only.
        Passed::ByValue | Passed::AsLent(_) | Passed::AsOptionalRef => value.to_string(),
    };
    let rest: String = (1..WORDS).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
    format!(
        "{{ let parts = stream::pack({value}, {}, &mut kept); {}{rest}}} ",
        parcel::stack_to_write(nested.is_deep),
        put(at, "parts[0]")
    )
}

/// It comes out of the stream `from`, which all such arguments of a call share.
pub fn argument(a: &str, nested: &Nested) -> Argument {
    let passed = match nested.passed {
        Passed::ByValue => a.to_string(),
        Passed::ByRef => format!("&{a}"),
        Passed::AsSlice => format!("&{a}[..]"),
        Passed::AsDeref => format!("&*{a}"),
        Passed::AsOptionalDeref => format!("{a}.as_deref()"),
        Passed::AsOptionalRef => format!("{a}.as_ref()"),
        Passed::AsLent(lent) => {
            let (made, passed) = lent.of(a);
            passed(&made)
        }
    };
    let prepared = format!("let {a} = <{} as stream::Data>::get(&mut from);", nested.source);
    // Objects may be in it. And they all come out of one stream, in their order: none may wait for another argument.
    Argument { declared: String::new(), prepared, passed, moves: true }
}

/// A struct or an enum in the view.
pub fn definition(krate: &Crate, definition: &Definition, own: Own<'_>) -> String {
    let Definition { name, is_enum, variants, .. } = definition;
    let fields = |fields: &[(String, String, Data)]| {
        let one = |(name, _, data): &(String, String, Data)| {
            format!(r#"{{"name": {}, "type": {}}}"#, name_of(name), data_use(data, own))
        };
        list(fields.iter().map(one))
    };
    let recursive = krate.data.iter().any(|d| d.is_recursive && d.name == *name);
    let recursive = if recursive { r#", "recursive": true"# } else { "" };
    let key = format!(r#", "stream": true{recursive}{}"#, key_mark(krate, name));
    if !is_enum {
        let fields = fields(&variants[0].fields);
        return format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}{key}}}"#, name_of(own.plain(name)));
    }
    let variants = variants.iter().map(|v| variant(&v.name, fields(&v.fields)));
    format!(r#"{{"name": {}, "kind": "enum", "variants": {}{key}}}"#, name_of(own.plain(name)), list(variants))
}

/// The type of a value in the view, where it is used.
pub fn json(nested: &Nested, own: Own<'_>) -> String {
    format!(r#"{{"kind": "stream", "of": {}}}"#, data_use(&nested.data, own))
}

/// `flat` also tells such a list from one that has a take function.
pub fn json_of_list(of: String, flat: bool) -> String {
    format!(r#"{{"kind": "vec", "of": {of}, "flat": {flat}}}"#)
}

pub fn json_of_box(of: String) -> String {
    format!(r#"{{"kind": "box", "of": {of}}}"#)
}

pub fn json_of_map(key: String, value: String, sorted: bool) -> String {
    format!(r#"{{"kind": "map", "key": {key}, "value": {value}, "sorted": {sorted}}}"#)
}

pub fn json_of_set(of: String, sorted: bool) -> String {
    format!(r#"{{"kind": "set", "of": {of}, "sorted": {sorted}}}"#)
}
