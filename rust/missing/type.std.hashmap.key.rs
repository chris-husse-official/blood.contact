// refused: `f` cannot be exposed: `x` has the type `HashMap<[u8; 2], u8>`, which is no data: it holds a `[u8; 2]`, which cannot be a key in Blood: a key is a num
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: std::collections::HashMap<[u8; 2], u8>) { loop {} }
