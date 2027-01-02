//! Values of the standard library that Blood has a type of its own for, or a number: `NonZero<T>`, an address. Each is
//! [`crate::subset::Shape::Scalar`] by the name that `take` gives it, and stands wherever a number does.

pub mod make;
pub mod runtime;
pub mod take;
