// refused: `f` cannot be exposed: the result `(u8,)` has one part, and Blood has no such tuple
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> (u8,) { loop {} }
