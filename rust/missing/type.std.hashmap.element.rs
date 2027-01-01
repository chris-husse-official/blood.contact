// refused: `f` cannot be exposed: `x` has the type `HashMap<K, V>`, which is no data: it holds a `K`, which is a value of Blood, which crosses alone, in an `Opti
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f<K: Eq + std::hash::Hash, V>(x: std::collections::HashMap<K, V>) { loop {} }
