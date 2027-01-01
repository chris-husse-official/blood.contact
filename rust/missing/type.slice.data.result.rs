// refused: `f` cannot be exposed: the result `&[String]` owns a text or a list that stays in Rust: return its parts, or a copy of it
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &Obj) -> &[String] { loop {} }
