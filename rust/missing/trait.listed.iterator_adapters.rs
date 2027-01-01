// refused: `Bytes::rev` cannot be exposed: the result `Rev<std::slice::Iter<'a, u8>>` is generic, so Blood needs a name for it with these parameters: `#[blood::e
pub use std::iter::Iterator;
#[blood::expose(traits = [Iterator], methods = [rev])]
pub type Bytes<'a> = std::slice::Iter<'a, u8>;
