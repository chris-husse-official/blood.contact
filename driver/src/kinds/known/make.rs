//! Its code in the wrappers, and its part of the view. All of it comes from two expressions: the words of a value, and the
//! value of some words.

use super::take::inside_nonzero;
use crate::encode::put;
use crate::kinds::data::make::implement;
use crate::kinds::scalar::make as scalar;

pub fn words(name: &str) -> usize {
    match name {
        "i128" | "u128" | "ipv6" => 2,
        "ip" | "socket_address" => 3,
        _ => 1,
    }
}

/// An expression for the words of `value`, which is a place: a `[u64; words(name)]`. It never panics.
fn to_words(name: &str, value: &str) -> String {
    if inside_nonzero(name).is_some() {
        return format!("[{value}.get() as u64]");
    }
    match name {
        "pointer" | "pointer_mut" => format!("[{value}.expose_provenance() as u64]"),
        name => format!("known::{name}_words(&{value})"),
    }
}

/// An expression for the `Option` of the value that the words `w` are.
fn of_words(name: &str, w: &[String]) -> String {
    if let Some(inside) = inside_nonzero(name) {
        return format!(
            "<{inside} as rt::convert::TryFrom<{wide}>>::try_from({} as {wide}).ok().and_then(rt::num::NonZero::new)",
            w[0],
            wide = if inside.starts_with('i') { "i64" } else { "u64" },
        );
    }
    match name {
        "pointer" => address("with_exposed_provenance", &w[0]),
        "pointer_mut" => address("with_exposed_provenance_mut", &w[0]),
        name => format!("known::{name}_of([{}])", w.join(", ")),
    }
}

fn address(make: &str, word: &str) -> String {
    format!("<usize as rt::convert::TryFrom<u64>>::try_from({word}).ok().map(|n| rt::ptr::{make}(n))")
}

pub fn encode(name: &str, value: &str, at: usize) -> String {
    let parts: String = (0..words(name)).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
    format!("{{ let parts = {}; {parts}}} ", to_words(name, value))
}

/// An expression for the value that the words are. It returns from the wrapper if they are none.
pub fn decode(name: &str, words_from: &str, at: usize) -> String {
    let w: Vec<_> = (0..words(name)).map(|k| format!("{words_from}[{}]", at + k)).collect();
    or_return(&of_words(name, &w))
}

/// The C parameter for one that Blood has as a number, and the expression that makes the value of it.
pub fn argument(a: &str, name: &str) -> Option<(String, String)> {
    let inside = inside_nonzero(name)?;
    let (declared, number) = scalar::taken(a, inside);
    Some((declared, or_return(&format!("rt::num::NonZero::new({number})"))))
}

fn or_return(option: &str) -> String {
    format!("match {option} {{ rt::option::Option::Some(v) => v, rt::option::Option::None => return PANICKED }}")
}

/// What `source` is in a stream. Only for one that is used: a crate may expose the same type as an object of its own.
pub fn implementation(source: &str, name: &str) -> String {
    let put = format!("for word in {} {{ to.word(word); }}", to_words(name, "(*self)"));
    let w: Vec<_> = (0..words(name)).map(|k| format!("w[{k}]")).collect();
    let get = format!(
        "let w: [u64; {}] = rt::array::from_fn(|_| from.word()); \
         match {} {{ Some(v) => v, None => rt::panic!(\"words from Blood that are no `{{}}`\", rt::any::type_name::<Self>()) }}",
        w.len(),
        of_words(name, &w),
    );
    implement(source, &put, &get, "")
}

/// What Blood has for it, by the name of a scalar.
pub fn in_blood(name: &'static str) -> &'static str {
    match name {
        "pointer" | "pointer_mut" => "u64",
        name => inside_nonzero(name).unwrap_or(name),
    }
}
