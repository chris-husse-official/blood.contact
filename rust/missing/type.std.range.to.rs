// refused: `x` has the type `RangeTo<usize>`, which is generic
#[blood::visible]
pub fn first(x: std::ops::RangeTo<usize>) -> usize { x.end }
