//! Whole numbers as themselves: `#[blood::expose(exact = [u64])] pub type Heap<T: Ord> = BinaryHeap<T>`.
//!
//! [`super::element`] has one Rust type for all types of Blood, and asks Blood whenever Rust compares or hashes a value.
//! For a number that is most of the work. So a crate can ask for its containers to be compiled for some numbers, too:
//! `BinaryHeap<u64>` next to `BinaryHeap<Any<..>>`. Blood's side is the same, and nobody who uses the library sees a
//! difference: the wrappers get the size of a value, and a number with a type of its own in Rust counts as a size.
//!
//! This holds for the type with the mark, and for every type that has values in common with it: a function that takes a
//! `Heap<T>` and a `Queue<T>` has one `T` for both. See [`settle`].
//!
//! Only whole numbers can do it. They are the same bytes on both sides, and have an order and a hash in both. A text
//! would have to move from Blood's memory to Rust's, which costs more than it saves.

pub mod make;
pub mod runtime;
mod settle;
pub mod take;

pub use self::settle::settle;
