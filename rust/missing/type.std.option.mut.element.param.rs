// refused: `f` cannot be exposed: `x` has the type `&mut Option<T>`, which would change a copy
#[blood::visible] pub fn f<T>(x: &mut Option<T>) { loop {} }
