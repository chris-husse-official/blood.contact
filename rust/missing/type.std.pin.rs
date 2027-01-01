// refused: `f` cannot be exposed: `x` has the type `Pin<Box<Obj>>`, which is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub t
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: std::pin::Pin<Box<Obj>>) { loop {} }
