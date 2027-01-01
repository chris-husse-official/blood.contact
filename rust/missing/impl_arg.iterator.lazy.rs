// refused: `f` cannot be exposed: it needs `impl Iterator<Item = u32>: Iterator`, which no type of Blood has for Rust: expose a free function that picks the type
#[blood::visible] pub fn f(x: impl Iterator<Item = u32>) -> u32 { 1 }
