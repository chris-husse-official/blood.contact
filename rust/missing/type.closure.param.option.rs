// refused: `f` cannot be exposed: `g` has the type `impl Fn()`, which cannot cross to Blood
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(g: Option<impl Fn()>) { loop {} }
