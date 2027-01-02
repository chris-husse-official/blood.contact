//! Types of Blood that Rust tells apart: `#![blood::tells_types(16)]` on a crate that asks for the `TypeId` of values.
//!
//! [`super::element`] has one Rust type for all types of Blood, `Any<N, P>` with the number of the type parameter as `P`. A
//! crate that keeps values by their `TypeId` would take one for another, so [`crate::told_apart`] refuses it. With the mark, Rust
//! has that many types for Blood's: `P` is [`FIRST`] and a number that the library gives to each type of Blood the first time that
//! one comes, and keeps for as long as the process runs. The wrappers have an instance for each number, and where a call says how
//! many words a value has, it says the number.
//!
//! - Only a parameter that is `'static` can be asked for, so only these are told apart, and what has values in common with one:
//!   see [`settle`]. All others are as they are without the mark.
//! - All these values have room for [`crate::erased::WORDS`], so that the sizes do not multiply the instances as well.
//! - The same type is the same number everywhere, whichever parameter it stands for. It is never one of Rust's own: to Rust, a
//!   `u64` of Blood's is no `u64`.
//! - Rust may keep code that makes a value, `T::default()` or a reader of serde's, and run it at any time: the type says which glue
//!   to ask. Each value made so has a glue that knows all that any function has asked of its type: see `runtime.rs`.
//! - With more types than numbers, the call that brings the first one too many is a trap.

pub mod make;
pub mod settle;

use rustc_ast::LitKind;
use rustc_ast::token::{LitKind as Token, TokenKind};
use rustc_ast::tokenstream::TokenTree;
use rustc_hir::{AttrArgs, Attribute, CRATE_HIR_ID};
use rustc_middle::ty::TyCtxt;
use rustc_span::Symbol;
use std::sync::OnceLock;

/// The number `P` of the first of these types. Those before are the numbers of parameters.
pub const FIRST: usize = 1000;

/// What a parameter needs, in the driver alone, if the types that it can be are told apart.
pub const NEED: &str = "a type of its own";

/// A call has a byte for each type.
const MOST: u128 = 200;

/// How many types the crate asks for.
pub fn count(tcx: TyCtxt<'_>) -> Option<usize> {
    static COUNT: OnceLock<Option<usize>> = OnceLock::new();
    *COUNT.get_or_init(|| {
        let name = [Symbol::intern("blood"), Symbol::intern("tells_types")];
        tcx.hir_attrs(CRATE_HIR_ID).iter().find(|mark| mark.path_matches(&name)).and_then(number)
    })
}

/// The number in the mark, if that is one that can be.
pub fn number(mark: &Attribute) -> Option<usize> {
    if mark.is_parsed_attr() {
        return None;
    }
    let AttrArgs::Delimited(arguments) = &mark.get_normal_item().args else { return None };
    let all: Vec<_> = arguments.tokens.iter().collect();
    let [TokenTree::Token(token, _)] = &all[..] else { return None };
    let TokenKind::Literal(literal) = token.kind else { return None };
    match (literal.kind, LitKind::from_token_lit(literal)) {
        (Token::Integer, Ok(LitKind::Int(number, _))) if (2..=MOST).contains(&number.get()) => Some(number.get() as usize),
        _ => None,
    }
}
