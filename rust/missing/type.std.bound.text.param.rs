// refused: `f` cannot be exposed: `x` has the type `Bound<String>`, which holds an object, a borrow or a value of a type parameter, which only a result can do
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: std::ops::Bound<String>) { loop {} }
