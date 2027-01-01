// refused: `f` cannot be exposed: `x` has the type `IoSlice<'_>`, which cannot be the element of a slice
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &[std::io::IoSlice<'_>]) { loop {} }
