//! Tuples of one part. Blood has none, and gets the part.

use super::Token;

#[cfg_attr(blood, blood::visible)]
pub fn single_numbers(a: (u8,), b: (f32,), c: &(i64,), d: &mut (u16,), e: Option<(bool,)>) -> (f64,) {
    d.0 += 1;
    (a.0 as f64 + b.0 as f64 + c.0 as f64 + e.map_or(0.0, |e| e.0 as u8 as f64),)
}

#[cfg_attr(blood, blood::visible)]
pub fn single_texts(a: (String,), all: Vec<(String,)>) -> Result<(Vec<(String,)>,), (String,)> {
    if all.is_empty() {
        return Err(a);
    }
    Ok((all.into_iter().chain([a]).collect(),))
}

#[cfg_attr(blood, blood::visible)]
pub fn single_object(a: (Token,), id: u32) -> Option<(Token,)> {
    (a.0.id() == id).then_some(a)
}

#[cfg_attr(blood, blood::visible)]
pub fn single_value<T>(a: (T,), all: &[(u8,)]) -> (T, (usize,)) {
    (a.0, (all.len(),))
}

#[cfg_attr(blood, blood::visible)]
pub fn single_closure(f: impl Fn((u8,)) -> (String,)) -> String {
    f((3,)).0 + &f((4,)).0
}
