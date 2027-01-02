//! Its code in the wrappers, and its part of the view.

use crate::encode::put;
use crate::parcel;
use crate::subset::{Crate, Data, Definition, Foreign, Nested, Passed};
use crate::view::{Own, data_use, key_mark, list, string, variant};
use crate::wrappers::Argument;
use std::fmt::Write;

fn implement(of: &str, put: &str, get: &str, more: &str) -> String {
    format!(
        "
        impl Data for {of} {{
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
        put = format!("match self {{ {put}{open}}}");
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
        Foreign::Map { source, key, value } => (
            source,
            format!("put_entries::<{key}, {value}>(rt::iter::IntoIterator::into_iter(self), to);"),
            format!("get_entries::<{key}, {value}, Self>(from)"),
        ),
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
        // Inside the call, so that an operation that goes on after it can have the texts and what borrows them.
        Passed::AsTexts => {
            format!("&{a}.iter().map(rt::string::String::as_str).collect::<rt::vec::Vec<&str>>()[..]")
        }
    };
    let prepared = format!("let {a} = <{} as stream::Data>::get(&mut from);", nested.source);
    Argument { declared: String::new(), prepared, passed, moves: false }
}

/// A struct or an enum in the view.
pub fn definition(krate: &Crate, definition: &Definition, own: Own<'_>) -> String {
    let Definition { name, is_enum, variants, .. } = definition;
    let fields = |fields: &[(String, String, Data)]| {
        let one = |(name, _, data): &(String, String, Data)| {
            format!(r#"{{"name": {}, "type": {}}}"#, string(name), data_use(data, own))
        };
        list(fields.iter().map(one))
    };
    let recursive = krate.data.iter().any(|d| d.is_recursive && d.name == *name);
    let recursive = if recursive { r#", "recursive": true"# } else { "" };
    let key = format!(r#", "stream": true{recursive}{}"#, key_mark(krate, name));
    if !is_enum {
        let fields = fields(&variants[0].fields);
        return format!(r#"{{"name": {}, "kind": "struct", "fields": {fields}{key}}}"#, string(own.plain(name)));
    }
    let variants = variants.iter().map(|v| variant(&v.name, fields(&v.fields)));
    format!(r#"{{"name": {}, "kind": "enum", "variants": {}{key}}}"#, string(own.plain(name)), list(variants))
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
