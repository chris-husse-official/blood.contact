// refused: `f` cannot be exposed: the closure `g` has `[Obj; 2]` in its type, which holds an object next to other values: pass them to the closure one by one
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(g: impl Fn([Obj; 2])) { loop {} }
