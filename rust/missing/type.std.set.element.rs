// refused: `f` cannot be exposed: `x` has the type `HashSet<T>`, which is no data: it holds a `T`, which is a value of Blood, which crosses alone, in an `Option`
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f<T: Eq + std::hash::Hash>(x: std::collections::HashSet<T>) { loop {} }
