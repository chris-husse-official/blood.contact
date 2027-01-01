// refused: `f` cannot be exposed: the result `&mut String` is `&mut`, and of what Rust lends, Blood can change in place an object that is not `Copy`, and the ele
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &mut Obj) -> &mut String { loop {} }
