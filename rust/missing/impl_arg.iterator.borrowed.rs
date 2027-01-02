// refused: it needs `I: IntoIterator`, which no type of Blood has for Rust
#[blood::visible]
pub struct Word<'a> { text: &'a str, seen: Vec<u8> }
#[blood::visible]
pub fn longest<'a, I: IntoIterator<Item = Word<'a>>>(all: I) -> usize { all.into_iter().map(|w| w.text.len() + w.seen.len()).max().unwrap_or(0) }
