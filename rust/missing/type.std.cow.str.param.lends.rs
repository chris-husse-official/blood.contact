// refused: its result borrows from `x`, which crosses as a copy
use std::borrow::Cow;

#[blood::visible]
pub struct Shown<'a>(Cow<'a, str>);

#[blood::visible]
pub fn shown<'a>(x: Cow<'a, str>) -> Shown<'a> {
    Shown(x)
}
