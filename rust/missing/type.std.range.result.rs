// refused: `f` cannot be exposed: the result `std::ops::Range<usize>` is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub type`
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> std::ops::Range<usize> { loop {} }
