// refused: `f` cannot be exposed: the result `Bound<Vec<String>>` is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub type`
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> std::ops::Bound<Vec<String>> { loop {} }
