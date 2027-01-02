// refused: it holds a `Word<'a>`, which has a lifetime parameter, so it holds a borrow
#[blood::visible]
pub struct Word<'a> { text: &'a str, seen: Vec<u8> }
#[blood::visible]
pub fn longest<'a>(all: Vec<Word<'a>>) -> usize { all.iter().map(|w| w.text.len() + w.seen.len()).max().unwrap_or(0) }
