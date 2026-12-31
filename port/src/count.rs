//! How many assertions a test makes, by its text. The same rule for Rust and for Blood:
//!
//! - an `assert` of any kind counts one, whatever is in it: `assert!`, `assert_eq!`, `itertools::assert_equal(..)`,
//!   `prop_assert!`, Blood's `assert`, `std.test.assert_eq(..)`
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

/// The assertions in `body`, and in the helpers it uses.
pub fn assertions(tokens: &[Token], body: Range<usize>, helpers: &[Helper]) -> usize {
    let mut used = BTreeSet::new();
    let mut open = vec![body.clone()];
    let mut count = 0;
    while let Some(range) = open.pop() {
        for at in range {
            let token = &tokens[at];
            if token.kind != Kind::Word || at.checked_sub(1).is_some_and(|before| tokens[before].is("fn")) {
                continue;
            }
            let known: Vec<_> = helpers.iter().enumerate().filter(|(_, h)| h.name == token.text).collect();
            if known.is_empty() {
                count += usize::from(is_assertion(tokens, at));
            } else if is_used(tokens, at) {
                for (i, helper) in known {
                    // One that is written in the body has been counted with the body.
                    let inside = body.start <= helper.body.start && helper.body.end <= body.end;
                    if !inside && used.insert(i) {
                        open.push(helper.body.clone());
                    }
                }
            }
        }
    }
    count
}

fn is_assertion(tokens: &[Token], at: usize) -> bool {
    let name = tokens[at].text;
    let next = tokens.get(at + 1);
    let called = next.is_some_and(|t| t.is("!") || t.is("(") || t.is(":"));
    match name {
        // In Blood a keyword. In Rust it never stands without its `!`.
        "assert" => true,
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
