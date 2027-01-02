//! Data of any size: values whose parts are all public, with lists, boxes and maps among them. Such a type may hold
//! itself. It crosses by value, in both directions, as a stream (see [`crate::parcel`]).

pub mod lent;
pub mod make;
pub mod maps;
pub mod runtime;
pub mod stand_in;
pub mod structs;
pub mod take;
pub mod types;

pub use self::types::{Added, Cell, Data, Definition, Foreign, Generics, Held, Lent, Nested, NotData, Passed};
