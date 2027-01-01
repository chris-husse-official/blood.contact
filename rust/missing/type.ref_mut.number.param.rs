// refused: `f` cannot be exposed: `x` has the type `&mut u64`, which would change a copy: only objects, texts and lists of numbers can be changed in place
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &mut u64) { loop {} }
