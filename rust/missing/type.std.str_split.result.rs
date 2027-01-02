// refused: the result `std::str::Split<'_, char>` is generic
#[blood::visible]
pub fn parts(x: &str) -> Option<std::str::Split<'_, char>> {
    Some(x.split('/'))
}
