// refused: `f` cannot be exposed: `x` has the type `u128`, which cannot cross to Blood
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: u128) { loop {} }
