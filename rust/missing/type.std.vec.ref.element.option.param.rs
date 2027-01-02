// refused: `f` cannot be exposed: `x` has the type `Option<&Vec<T>>`, which borrows what crosses as a copy
#[blood::visible] pub fn f<T>(x: Option<&Vec<T>>) { loop {} }
