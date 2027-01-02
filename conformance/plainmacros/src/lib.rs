//! Someone else's procedural macro: it has never heard of Blood.

use proc_macro::{Delimiter, Group, TokenStream, TokenTree};

/// Puts the body of a function into a block of its own, and adds `more` to what that gives.
#[proc_macro_attribute]
pub fn plus(more: TokenStream, item: TokenStream) -> TokenStream {
    let mut tokens: Vec<TokenTree> = item.into_iter().collect();
    let Some(TokenTree::Group(body)) = tokens.pop() else { panic!("`plus` belongs on a function") };
    let sum = format!("({more}) + {body}").parse().unwrap();
    tokens.push(Group::new(Delimiter::Brace, sum).into());
    tokens.into_iter().collect()
}
