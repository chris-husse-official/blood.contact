// refused: `f` cannot be exposed: `x` has the type `BTreeMap<K, V>`, which is no data: it holds a `K`, which is a value of Blood, which crosses alone, in an `Opt
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f<K: Ord, V>(x: std::collections::BTreeMap<K, V>) { loop {} }
