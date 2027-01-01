// refused: `f` cannot be exposed: the result `Vec<&[u8]>` is no data: it holds a `&[u8]`, which is a borrow, and data owns all its parts. As an object it needs a
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &Obj) -> Vec<&[u8]> { loop {} }
