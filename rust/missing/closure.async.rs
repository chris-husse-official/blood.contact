// refused: `f` cannot be exposed: it needs `impl AsyncFn(u64) -> u8: AsyncFn<(u64,)>`, which no type of Blood has for Rust: expose a free function that picks the
#[blood::visible] pub async fn f(g: impl AsyncFn(u64) -> u8) {}
