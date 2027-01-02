//! `Pin<P>` without a name of its own: `self: Pin<&mut Self>`, `Pin<Box<T>>`. It crosses as the pointer in it, and the wrapper pins
//! and unpins. It does only what Rust calls safe: Blood moves what it has, so what is not `Unpin` is never lent to it, or taken from
//! it, as a `Pin<&mut T>`.

pub mod make;
pub mod take;
