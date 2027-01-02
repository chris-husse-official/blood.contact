// refused: it needs `I: IntoIterator`, which no type of Blood has for Rust
#[blood::visible(data)]
#[derive(Clone, Copy)]
pub struct Width(pub u16);

impl From<u16> for Width {
    fn from(x: u16) -> Self {
        Width(x)
    }
}

#[blood::visible]
pub fn total<I>(all: I) -> u16
where
    I: IntoIterator,
    I::Item: Into<Width>,
{
    all.into_iter().map(|x| x.into().0).sum()
}
