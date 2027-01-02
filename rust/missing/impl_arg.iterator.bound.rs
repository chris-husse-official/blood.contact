// refused: it needs `I: IntoIterator`, which no type of Blood has for Rust
#[blood::visible]
pub fn total<I>(all: I) -> usize
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    all.into_iter().map(|x| x.as_ref().len()).sum()
}
