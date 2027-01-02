// refused: `Step` cannot be a trait in Blood: `Out` is a type or a constant, and not a function
#[blood::visible] pub trait Step { type Out; fn n(&self) -> u8; }
