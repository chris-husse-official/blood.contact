// refused: `f` cannot be exposed: it needs `K: Key`, which no type of Blood has for Rust: expose a free function that picks the types
pub trait Key { fn n(&self) -> u8; }
#[blood::visible] pub fn f<K: Key>(k: K) {}
