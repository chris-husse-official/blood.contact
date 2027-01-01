// refused: `f` cannot be exposed: the result `[Obj; 5]` cannot cross to Blood: it holds a `Obj`, which has a private field, so Blood cannot see into it
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> [Obj; 5] { loop {} }
