//! Its code in the wrappers, and its part of the view.

use crate::subset::{Data, Definition, Foreign, Passed};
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

/// The expression for one argument, out of the stream `from`, and how the call takes it as the variable `name`.
pub fn argument(source: &str, passed: Passed, name: &str) -> (String, String) {
    let value = format!("<{source} as stream::Data>::get(&mut from)");
    let taken = match passed {
        Passed::ByValue => name.to_string(),
        Passed::ByRef => format!("&{name}"),
        Passed::AsSlice => format!("&{name}[..]"),
        // Inside the call, so that an operation that goes on after it can have the texts and what borrows them.
        Passed::AsTexts => format!("&{name}.iter().map(rt::string::String::as_str).collect::<rt::vec::Vec<&str>>()[..]"),
    };
    (value, taken)
}
