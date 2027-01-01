// refused: `O::m` cannot be exposed: `self` has the type `Arc<O>`, which is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub ty
#[blood::visible] pub struct O { v: Vec<u8> } impl O { pub fn m(self: std::sync::Arc<Self>) {} }
