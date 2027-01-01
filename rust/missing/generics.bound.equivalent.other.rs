// refused: `f` cannot be exposed: it needs `Q: Same<K>`, which no type of Blood has for Rust: expose a free function that picks the types
pub trait Same<K> { fn same(&self, k: &K) -> bool; }
#[blood::visible] pub fn f<K, Q: Same<K>>(k: K, q: Q) -> bool { q.same(&k) }
