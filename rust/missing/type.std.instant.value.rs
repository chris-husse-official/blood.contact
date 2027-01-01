// refused: `f` cannot be exposed: `x` has the type `Instant`, which is not exposed to Blood: re-export it with `#[blood::expose] pub use`
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: std::time::Instant) { loop {} }
