// refused: `f` cannot be exposed: `x` has the type `std::ops::Range<usize>`, which is generic, so Blood needs a name for it with these parameters: `#[blood::expo
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: std::ops::Range<usize>) { loop {} }
