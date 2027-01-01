// refused: `O::m` cannot be exposed: `self` has the type `Pin<&mut O>`, which is generic, so Blood needs a name for it with these parameters: `#[blood::expose] p
#[blood::visible] pub struct O { v: Vec<u8> } impl O { pub fn m(self: std::pin::Pin<&mut Self>) {} }
