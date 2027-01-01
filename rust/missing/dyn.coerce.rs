// refused: `area` cannot be exposed: `of` has the type `Box<(dyn Shape + 'static)>`, which is generic, so Blood needs a name for it with these parameters: `#[blo
pub trait Shape { fn area(&self) -> f64; }
#[blood::visible] pub struct Square { side: f64 }
impl Shape for Square { fn area(&self) -> f64 { self.side } }
#[blood::visible] pub fn area(of: Box<dyn Shape>) -> f64 { of.area() }
