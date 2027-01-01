//! Data of any size as a stream, the same on every target. It is two buffers, each written and read once from front to
//! back: `u64` words, and the bytes of all texts one after the other.
//!
//! | Value | In the stream |
//! |---|---|
//! | scalar, `char` | one word, sign-extended or as its bits |
//! | `Duration` | one word, the nanoseconds |
//! | `String` | its length; the bytes go to the texts |
//! | struct, tuple, array | its parts in order |
//! | enum, `Option`, `Result` | the number of the variant, then the parts of that one only |
//! | `Box` | what is in it |
//! | list, set | its length, then the elements |
//! | map | its length, then each key and its value |
//! | list of numbers or of structs that both languages lay out like C | its length, then the elements as Rust has them, filled up to a whole word |
//!
//! A **result** stays in Rust's buffers while Blood reads it. The result of the wrapper is six words: the start and the length of the
//! words and of the texts, and the two capacities. The capacities are 0 if the buffers belong to the thread, which
//! writes the next result into them. Otherwise the caller gives the six words to `0release` when it has read the
//! value.
//!
//! The **arguments** of one call share one stream, in the order of the parameters. The wrapper takes it after all
//! others: words, their number, texts, their length.
//!
//! A type that can hold itself has no end of its own, so both languages look at how much stack is left before each
//! value of one. With less than [`margin`], Rust panics and Blood traps, before the stack itself ends the program.
//! What a program may nest thus depends on its stack and on the types, and on nothing else.

mod runtime;
mod stack;

pub use self::stack::{margin, recursive};

use crate::kinds::data::make as data;
use crate::subset::{Crate, Data, Definition, Foreign};
use crate::view::string;
use crate::wrappers::extern_function;
use std::fmt::Write;

/// The words that say where a result is.
pub const WORDS: usize = 6;

/// The module with everything that writes and reads streams.
pub fn module(definitions: &[Definition], foreign: &[Foreign]) -> String {
    let mut source = runtime::source();
    if definitions.iter().any(|d| d.is_recursive) {
        let _ = write!(source, "{}\n        const MARGIN: usize = {};\n", stack::STACK, margin(definitions));
    }
    definitions.iter().for_each(|d| source += &data::implementation(d));
    foreign.iter().for_each(|f| source += &data::implementation_of_foreign(f));
    source + "    }\n"
}

/// The wrappers that the view names for all streams.
pub fn shared_wrappers(krate: &Crate) -> String {
    let body = "            unsafe { stream::release(parts) }; Reply { status: 0, word: 0 }\n";
    let mut source = extern_function(&krate.release_symbol(), &["parts: *const u64".into()], body);
    if let Some(symbol) = krate.stack_symbol() {
        let body = "            Reply { status: 0, word: stream::stack_end() as u64 }\n";
        source += &extern_function(&symbol, &[], body);
    }
    source
}

/// What the view says about them.
pub fn shared_json(krate: &Crate) -> String {
    let release = string(&krate.release_symbol());
    let stack = krate.stack_symbol().map(|symbol| {
        format!(r#", "stack": {}, "margin": {}"#, string(&symbol), margin(&krate.data))
    });
    format!(r#"{{"release": {release}{}}}"#, stack.unwrap_or_default())
}

/// The statement that every place needs in front of all others in which [`crate::encode::encode`] writes a value of this kind.
pub const KEPT: &str = "let mut kept = stream::Kept::default();";

/// The parameters that all streamed arguments of a call share.
pub const PARAMETERS: &str = "words: *const u64, words_len: u64, texts: *const u8, texts_len: u64";

/// The statement that starts to read them. `is_deep` says whether one of them is of a type that holds itself.
pub fn reader(is_deep: bool) -> String {
    format!(
        "let mut from = unsafe {{ stream::Reader::new(slice(words, words_len as usize), \
         rt::str::from_utf8_unchecked(slice(texts, texts_len as usize)), {}) }};",
        stack_to_read(is_deep)
    )
}

/// How far down the stack may be used to read the arguments.
fn stack_to_read(is_deep: bool) -> &'static str {
    if is_deep { "stream::stack_end()" } else { "0" }
}

/// How far down it may be used to write a result.
pub fn stack_to_write(is_deep: bool) -> &'static str {
    if is_deep { "stream::stack_to_write()" } else { "0" }
}

impl Data {
    /// The type for the view.
    pub fn json(&self, named: &dyn Fn(&str) -> String) -> String {
        let of = |kind: &str, of: &Data| format!(r#"{{"kind": "{kind}", "of": {}}}"#, of.json(named));
        match self {
            Data::Unit => r#"{"kind": "unit"}"#.into(),
            Data::Scalar(name) => format!(r#"{{"kind": "{name}"}}"#),
            Data::String => r#"{"kind": "string"}"#.into(),
            // `flat` also tells such a list from one that has a take function.
            Data::List { of: element, flat } => {
                format!(r#"{{"kind": "vec", "of": {}, "flat": {flat}}}"#, element.json(named))
            }
            Data::Boxed(inner) => of("box", inner),
            Data::Option(some) => of("option", some),
            Data::Result(ok, error) => {
                format!(r#"{{"kind": "result", "ok": {}, "error": {}}}"#, ok.json(named), error.json(named))
            }
            Data::Tuple(parts) => {
                let parts: Vec<_> = parts.iter().map(|part| part.json(named)).collect();
                format!(r#"{{"kind": "tuple", "parts": [{}]}}"#, parts.join(", "))
            }
            Data::Array(element, len) => {
                format!(r#"{{"kind": "array", "of": {}, "len": {len}}}"#, element.json(named))
            }
            Data::Map { key, value, sorted } => {
                let (key, value) = (key.json(named), value.json(named));
                format!(r#"{{"kind": "map", "key": {key}, "value": {value}, "sorted": {sorted}}}"#)
            }
            Data::Set { of: element, sorted } => {
                format!(r#"{{"kind": "set", "of": {}, "sorted": {sorted}}}"#, element.json(named))
            }
            Data::Named(name) => named(name),
        }
    }
}
