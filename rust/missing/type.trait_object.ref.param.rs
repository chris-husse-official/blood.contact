// refused: `f` cannot be exposed: `x` has the type `dyn Shape`, which cannot cross to Blood
pub trait Shape { fn area(&self) -> f64; }
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(x: &dyn Shape) -> f64 { loop {} }
