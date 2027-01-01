// refused: `f` cannot be exposed: it needs `T: Borsh`, which no type of Blood has for Rust: expose a free function that picks the types
pub trait Borsh { fn to(&self) -> u8; }
#[blood::visible] pub fn f<T: Borsh>(x: T) -> u8 { x.to() }
