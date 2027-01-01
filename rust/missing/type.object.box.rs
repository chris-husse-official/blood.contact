// refused: `f` cannot be exposed: the result `Box<Obj>` is no data: it holds a `Obj`, which has a private field, so Blood cannot see into it. As an object it nee
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> Box<Obj> { loop {} }
