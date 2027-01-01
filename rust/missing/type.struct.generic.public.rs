// refused: `Pair` is generic: give it its parameters, as in `#[blood::expose] pub type Name = Type<u8>;`
#[blood::visible] pub struct Pair<T> { pub a: T }
#[blood::visible] pub fn f<T>(x: Pair<T>) {}
