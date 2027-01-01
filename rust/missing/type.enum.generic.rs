// refused: `Act` is generic: give it its parameters, as in `#[blood::expose] pub type Name = Type<u8>;`
#[blood::visible] pub enum Act<T> { Keep(T), Drop }
#[blood::visible] pub fn f<T>(x: Act<T>) {}
