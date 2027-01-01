// refused: `f` cannot be exposed: `x` has the type `Kind`, which cannot be the element of a slice
#[blood::visible] #[derive(Clone, Copy)] pub enum Kind { A, B }
#[blood::visible] pub fn f(x: &[Kind]) {}
