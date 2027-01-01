// refused: `f` cannot be exposed: the error `G<'_>` borrows, and an error can only be a value of its own: remove its mark, and Blood gets its text
#[blood::visible] pub struct G<'a>(&'a str);
#[blood::visible] pub fn f(x: &str) -> Result<u8, G<'_>> { Ok(1) }
