// refused: `f` cannot be exposed: the result `*const u8` cannot cross to Blood
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &Obj) -> *const u8 { loop {} }
