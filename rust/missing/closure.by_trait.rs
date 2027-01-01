// refused: `f` cannot be exposed: it needs `impl R: R`, which no type of Blood has for Rust: expose a free function that picks the types
pub trait R { fn r(&self) -> u8; } impl<F: Fn() -> u8> R for F { fn r(&self) -> u8 { self() } }
#[blood::visible] pub fn f(x: impl R) {}
