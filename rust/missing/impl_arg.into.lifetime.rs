// refused: `impl Into<Args<'a>>: Into<Args<'a>>`, which no type of Blood has
pub struct Args<'a>(&'a str);

impl<'a> From<&'a str> for Args<'a> {
    fn from(x: &'a str) -> Self {
        Args(x)
    }
}

#[blood::visible]
pub fn total<'a>(x: impl Into<Args<'a>>) -> usize {
    x.into().0.len()
}
