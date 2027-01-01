// refused: `f` cannot be exposed: the result `Vec<Bits>` is no data: it holds a `Bits`, which has a private field, so Blood cannot see into it. As an object it n
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> Vec<Bits> { loop {} }
