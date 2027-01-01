//! A container that asks its values in the middle of a change.
pub use std::iter::{Extend, FromIterator};
pub use std::ops::{BitAnd, BitOr};


/// In order. An insertion compares, and one into a full node moves half of it to a new one.
/// The traits take two borrows, a list, and more of the same.
#[cfg_attr(blood, blood::expose(traits = [BitAnd, BitOr, FromIterator, Extend]))]
pub type Ranked<T: Ord + Clone> = std::collections::BTreeSet<T>;
