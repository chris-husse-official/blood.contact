// refused: `f` cannot be exposed: `x` has the type `Vec<(T, Tree)>`, which is no data: it holds a `T`, which is a value of Blood
#[blood::visible] pub struct Tree { pub kids: Vec<Tree> }
#[blood::visible] pub fn f<T>(x: Vec<(T, Tree)>) { loop {} }
