// refused: it needs `I: IntoIterator`, which no type of Blood has for Rust
pub struct Word<'a>(&'a str);

impl<'a> From<&'a str> for Word<'a> {
    fn from(x: &'a str) -> Self {
        Word(x)
    }
}

#[blood::visible]
pub fn total<'a, I>(all: I) -> usize
where
    I: IntoIterator,
    I::Item: Into<Word<'a>>,
{
    all.into_iter().map(|x| x.into().0.len()).sum()
}
