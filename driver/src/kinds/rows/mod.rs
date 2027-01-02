//! Lists and other collections of what has a value of a type parameter in it, for Blood always a list.

pub mod make;
pub mod take;

use crate::subset::Shape;

#[derive(Clone)]
pub struct Rows {
    /// An element, or for a map a tuple of a key and its value.
    pub of: Shape,
    pub source: Collection,
}

/// What Rust has for the list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    Vec,
    /// `Box<[T]>`
    Slice,
    VecDeque,
    HashSet,
    BTreeSet,
    HashMap,
    BTreeMap,
}
