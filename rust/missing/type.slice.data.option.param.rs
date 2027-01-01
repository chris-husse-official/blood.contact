// refused: `f` cannot be exposed: `x` has the type `Option<&[String]>`, which borrows what crosses as a copy: take the value without the `&`
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: Option<&[String]>) { loop {} }
