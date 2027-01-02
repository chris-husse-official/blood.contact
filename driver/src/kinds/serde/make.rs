//! Its code in the wrappers, and its part of the view.

use super::runtime;
use crate::encode::{checked, hand_over};
use crate::subset::{Crate, Function, Value};
use crate::view::{name_of, string};
use crate::wrappers::{Argument, extern_function};
use std::fmt::Write;

/// Named so that no crate of the user's can be meant.
pub const SERDE: &str = "__blood_serde";

/// What the wrappers need of serde.
pub fn bridge(krate: &Crate) -> String {
    let mut source = format!(
        "\n    extern crate {SERDE} as serde;\n    mod serde_bridge {{\n{}\n    }}\n",
        runtime::BRIDGE
    );
    if krate.keeps_serde_values() {
        source += &format!("    mod serde_any {{\n{}\n    }}\n", runtime::ANY);
    }
    source
}

/// For functions that take or give any value of Blood's: see `take.rs`.
pub fn values(krate: &Crate) -> String {
    let [shape, describe] = value_symbols(krate);
    let text = "unsafe { rt::str::from_utf8_unchecked(slice(text, text_len as usize)) }";
    let known = "Reply { status: 0, word: serde_bridge::known(low, high) }";
    let id = ["low: u64", "high: u64"].map(String::from);
    let description =
        ["words: *const u64", "words_len: u64", "text: *const u8", "text_len: u64"].map(String::from);
    let described = format!(
        "            let words = unsafe {{ slice(words, words_len as usize) }};
            Reply {{ status: 0, word: serde_bridge::describe(low, high, words, {text}) }}\n"
    );
    extern_function(&shape, &id, &format!("            {known}\n"))
        + &extern_function(&describe, &[&id[..], &description].concat(), &described)
}

/// The wrappers that give the number of a type's description, and that take the description.
pub fn value_symbols(krate: &Crate) -> [String; 2] {
    ["shape", "describe"].map(|name| format!("__blood_{}__0{name}", krate.name))
}

/// The C parameters for the types that Blood fills in: the number of each one's description.
pub fn declared_types(function: &Function) -> Vec<String> {
    (0..function.generics.len()).map(|of| format!("t{of}: u64")).collect()
}

/// The future of a call, with the statements that come `before` it. It says which types it is to read each time it goes on: that may be on another thread.
pub fn future(function: &Function, before: &str, call: &str) -> String {
    let read = function.generics.iter().enumerate().filter(|(_, value)| value.read);
    read.fold(format!("async move {{ {before}{call}.await }}"), |future, (of, _)| {
        format!("serde_bridge::expecting::<{of}, _>(t{of}, {future})")
    })
}

/// The variable `t<of>` of each type that Blood fills in, and which one the call is to read.
pub fn types(function: &Function) -> String {
    let mut body = String::new();
    for (of, value) in function.generics.iter().enumerate() {
        let _ = writeln!(body, "            let t{of} = unsafe {{ serde_bridge::shape(t{of}) }};");
        if value.read && function.awaited.is_none() {
            let _ = writeln!(body, "            let _expected{of} = serde_bridge::expect::<{of}>(t{of});");
        }
    }
    body
}

/// How the call names the types that Blood fills in. Any other type parameter is an `impl Serialize`, which an argument
/// gives.
pub fn named_types(function: &Function) -> String {
    let named = function.generics.iter().enumerate().filter(|(_, value)| value.is_named);
    let types = named.map(|(of, _)| format!("serde_bridge::Blood<'_, {of}>")).collect::<Vec<_>>().join(", ");
    if types.is_empty() { types } else { format!("::<{types}>") }
}

/// The buffer with the words of the value, and its text.
pub const WORDS: usize = 6;

pub fn encode(of: usize, list: bool, value: &str, at: usize) -> String {
    format!(
        "{{ let (words, text) = {}; {}{}}} ",
        match list {
            true => format!("serde_bridge::Blood::all_taken({value}, t{of})"),
            false => format!("{value}.taken(t{of})"),
        },
        hand_over(at, "words"),
        hand_over(at + 3, "text.into_bytes()")
    )
}

/// With `owned` the wrapper makes a copy.
pub fn argument(a: &str, of: usize, owned: bool, list: bool) -> Argument {
    let len = |of: &str| checked("usize", "u64", &format!("{a}_{of}_len"));
    let make = match (list, owned) {
        (false, false) => "lent",
        (false, true) => "owned",
        (true, false) => "all_lent",
        (true, true) => "all_owned",
    };
    Argument::new(
        a,
        format!("{a}_words: *const u64, {a}_words_len: u64, {a}_text: *const u8, {a}_text_len: u64"),
        format!(
            "serde_bridge::Blood::<{of}>::{make}(t{of}, slice({a}_words, {}), \
             rt::str::from_utf8_unchecked(slice({a}_text, {})))",
            len("words"),
            len("text")
        ),
    )
}

/// Behind a `&`.
pub fn argument_lent(a: &str, of: usize, owned: bool, list: bool) -> Argument {
    Argument { passed: format!("&{a}"), ..argument(a, of, owned, list) }
}

/// The type in the view.
pub fn json(of: usize, list: bool) -> String {
    match list {
        false => format!(r#"{{"kind": "value", "of": {of}}}"#),
        true => format!(r#"{{"kind": "value", "of": {of}, "list": true}}"#),
    }
}

/// A type parameter of a function in the view.
pub fn parameter_json(value: &Value) -> String {
    let Value { name, write, read, .. } = value;
    format!(r#"{{"name": {}, "write": {write}, "read": {read}}}"#, name_of(name))
}

/// What the view says for all functions with such a parameter.
pub fn shared_json(krate: &Crate) -> String {
    let [shape, describe] = value_symbols(krate).map(|symbol| string(&symbol));
    format!(r#"{{"shape": {shape}, "describe": {describe}}}"#)
}
