// refused: it has a bound on a lifetime
#[blood::visible]
pub struct Shown<'a>(&'a str);

#[blood::visible]
pub fn shown(x: &str) -> Shown<'_> {
    Shown(x)
}

impl Shown<'_> {
    pub fn count(self) -> usize
    where
        Self: Sized,
    {
        self.0.len()
    }
}
