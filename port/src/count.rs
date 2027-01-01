//! How many assertions a test makes and which functions it calls, by its text. The same rule for Rust and for Blood:
//!
//! - an `assert` of any kind counts one, whatever is in it: `assert!`, `assert_eq!`, `itertools::assert_equal(..)`,
//!   `prop_assert!`, Blood's `assert`, `std.test.assert_eq(..)`
//! - `let assert .Some(x) = ..` counts none: it is what `.unwrap()` is in Rust
//! - `assert false` counts none: it is what `panic!()` and `unreachable!()` are in Rust
//! - a function or macro of the same file that the test uses counts what is in it, once, however often it is used

use crate::lex::{Kind, Token, closing};
use std::collections::BTreeSet;
use std::ops::Range;

/// A function or a macro that a test may use.
#[derive(Debug, Clone)]
pub struct Helper<'a> {
    pub name: &'a str,
    pub body: Range<usize>,
}

/// `body`, and the bodies of the helpers it uses, each once.
fn reached(tokens: &[Token], body: Range<usize>, helpers: &[Helper]) -> Vec<Range<usize>> {
    let mut used = BTreeSet::new();
    let mut ranges = vec![body.clone()];
    let mut next = 0;
    while let Some(range) = ranges.get(next).cloned() {
        next += 1;
        for at in range.filter(|&at| is_name(tokens, at) && is_used(tokens, at)) {
            for (i, helper) in helpers.iter().enumerate().filter(|(_, h)| h.name == tokens[at].text) {
                // One that is written in the body has been counted with the body.
                let inside = body.start <= helper.body.start && helper.body.end <= body.end;
                if !inside && used.insert(i) {
                    ranges.push(helper.body.clone());
                }
            }
        }
    }
    ranges
}

/// A word, but not the name of a function where it is written.
fn is_name(tokens: &[Token], at: usize) -> bool {
    tokens[at].kind == Kind::Word && !at.checked_sub(1).is_some_and(|before| tokens[before].is("fn"))
}

/// The assertions in `body`, and in the helpers it uses.
pub fn assertions(tokens: &[Token], body: Range<usize>, helpers: &[Helper]) -> usize {
    let counts =
        |at: &usize| !helpers.iter().any(|h| h.name == tokens[*at].text) && is_assertion(tokens, *at);
    reached(tokens, body, helpers)
        .into_iter()
        .flatten()
        .filter(|&at| is_name(tokens, at))
        .filter(counts)
        .count()
}

/// The names in `body` and in the helpers it uses that may be functions.
pub fn calls(tokens: &[Token], body: Range<usize>, helpers: &[Helper]) -> BTreeSet<String> {
    let all = reached(tokens, body, helpers).into_iter().flatten();
    let is_call = |at: usize| {
        // The `$name` of a macro stands for another name.
        if at > 0 && tokens[at - 1].is("$") {
            return false;
        }
        let after = |i: usize, mark| tokens.get(at + i).is_some_and(|t| t.is(mark));
        let in_path = at > 0 && [":", "."].iter().any(|mark| tokens[at - 1].is(mark));
        // `a(`, `a::<T>(` and Blood's `a<T>(`, or `T::a` as an argument.
        after(1, "(")
            || after(1, "<")
            || (after(1, ":") && after(2, ":") && after(3, "<"))
            || (in_path && (after(1, ")") || after(1, ",")))
    };
    all.filter(|&at| is_name(tokens, at) && is_call(at)).map(|at| tokens[at].text.to_string()).collect()
}

fn is_assertion(tokens: &[Token], at: usize) -> bool {
    let name = tokens[at].text;
    let next = tokens.get(at + 1);
    let called = next.is_some_and(|t| t.is("!") || t.is("(") || t.is(":"));
    match name {
        // In Blood a keyword. In Rust it never stands without its `!`.
        "assert" => {
            !at.checked_sub(1).is_some_and(|before| tokens[before].is("let"))
                && !next.is_some_and(|t| t.is("false"))
        }
        // Quickcheck's assertion that a closure panics.
        "must_fail" => called,
        _ => called && ["assert_", "prop_assert", "debug_assert"].iter().any(|start| name.starts_with(start)),
    }
}

/// Called, or given to another function: not a field, a method or a variable of the same name.
fn is_used(tokens: &[Token], at: usize) -> bool {
    let before = at.checked_sub(1).map(|i| &tokens[i]);
    let after = tokens.get(at + 1);
    let any = |token: Option<&Token>, marks: &[&str]| token.is_some_and(|t| marks.iter().any(|m| t.is(m)));
    !any(before, &["."])
        && (any(after, &["(", "!", ":", "<"]) || (any(before, &["(", ","]) && any(after, &[")", ","])))
}

/// The range of `{ .. }` that comes next, without passing a `;`. In Blood `needs { .. }` and the like come before it.
pub fn body(tokens: &[Token], from: usize) -> Option<Range<usize>> {
    let mut at = from;
    while at < tokens.len() {
        let clause = at > 0 && ["needs", "fails", "from"].iter().any(|word| tokens[at - 1].is(word));
        if tokens[at].is("{") && !clause {
            return Some(at..closing(tokens, at));
        }
        if tokens[at].is(";") {
            return None;
        }
        at =
            if ["(", "[", "{"].iter().any(|mark| tokens[at].is(mark)) { closing(tokens, at) } else { at + 1 };
    }
    None
}
