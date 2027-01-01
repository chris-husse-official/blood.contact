// refused: `f` cannot be exposed: `x` has the type `Result<T, String>`, which cannot cross to Blood: it holds a `T`, which is a value of Blood, which crosses alo
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f<T>(x: Result<T, String>) { loop {} }
