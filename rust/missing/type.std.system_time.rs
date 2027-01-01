// refused: `f` cannot be exposed: the result `SystemTime` is not exposed to Blood: re-export it with `#[blood::expose] pub use`
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f() -> std::time::SystemTime { loop {} }
