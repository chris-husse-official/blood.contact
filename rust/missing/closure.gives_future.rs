// refused: `f` cannot be exposed: it needs `F: Future`, which no type of Blood has for Rust: expose a free function that picks the types
#[blood::visible] pub fn f<F: Future<Output = u8>>(g: impl Fn(u64) -> F) {}
