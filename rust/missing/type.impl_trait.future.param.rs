// refused: `f` cannot be exposed: it needs `impl Future<Output = u8>: Future`, which no type of Blood has for Rust: expose a free function that picks the types
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: impl Future<Output = u8>) { loop {} }
