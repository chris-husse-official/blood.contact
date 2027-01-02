// refused: the result `&'static str` cannot be the element of a slice
#[blood::visible]
pub fn names() -> &'static [&'static str] {
    &["a", "b"]
}
