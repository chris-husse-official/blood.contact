//! Tuples of more than four parts, and arrays of as many objects.

use super::Token;
use std::collections::BTreeMap;

pub type WideRow = (u8, String, Option<i64>, (f32, bool), Vec<u16>);

#[cfg_attr(blood, blood::visible)]
pub fn wide_numbers(x: (u8, i16, f64, bool, char, u64)) -> (u64, char, bool, f64, i16, u8) {
    (x.5, x.4, x.3, x.2, x.1, x.0)
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_rows(rows: Vec<WideRow>) -> Result<BTreeMap<(u8, u8, u8, u8, u8), WideRow>, String> {
    rows.into_iter()
        .map(|row| if row.0 < 100 { Ok(((0, 1, 2, 3, row.0), row)) } else { Err(format!("{} is too large", row.0)) })
        .collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_most(n: u8) -> (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, String) {
    (n, n + 1, n + 2, n + 3, n + 4, n + 5, n + 6, n + 7, n + 8, n + 9, n + 10, "end".into())
}

/// Each part crosses as it does alone.
#[cfg_attr(blood, blood::visible)]
pub fn wide_mixed<'a, T>(token: &'a Token, value: T, text: &str) -> (Token, T, &'a Token, u32, Vec<String>, usize) {
    (Token::new(token.id() + 1, text), value, token, token.id(), vec![text.into()], text.len())
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_closure(f: impl Fn((u8, u8, u8, u8, String)) -> (String, u8, u8, u8, u8)) -> String {
    format!("{:?}", f((1, 2, 3, 4, "five".into())))
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_tokens(from: u32) -> [Token; 6] {
    std::array::from_fn(|i| Token::new(from + i as u32, "token"))
}

/// A parameter for each of them.
#[cfg_attr(blood, blood::visible)]
pub fn wide_ids(tokens: [&Token; 5]) -> Vec<u32> {
    tokens.iter().map(|token| token.id()).collect()
}
