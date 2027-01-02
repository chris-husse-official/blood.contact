//! `smallvec` for Blood: a name for each of its types with each number of inline elements that the tests use, and a function
//! for what has no such name.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.


use upstream::Array;

pub use std::io::Write;
pub use upstream::ExtendFromSlice;
pub use std::borrow::Borrow;
pub use std::convert::{AsRef, From};
pub use std::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator};

/// What a `SmallVec` with any number of inline elements has besides its methods.
pub trait ByHand: Sized {
    type Item;

    /// `insert_many`, from an iterator that asks `next`, and says that there are at least `hint`.
    ///
    /// By hand: iterator-parameters.
    fn insert_many_hinted(&mut self, index: usize, hint: usize, next: impl FnMut() -> Option<Self::Item>);
}

/// An iterator of a function, which also says what it is told to say about how many there are.
struct Hinted<F> {
    next: F,
    hint: usize,
}

impl<T, F: FnMut() -> Option<T>> Iterator for Hinted<F> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        (self.next)()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.hint, None)
    }
}

impl<A: Array> ByHand for upstream::SmallVec<A> {
    type Item = A::Item;

    fn insert_many_hinted(&mut self, index: usize, hint: usize, next: impl FnMut() -> Option<A::Item>) {
        self.insert_many(index, Hinted { next, hint })
    }
}

/// An iterator that is asked for one after the other, where a list would do as well: `extend_asked`.
#[cfg_attr(blood, blood::expose(methods = []))]
pub type Asked<T: PartialEq> = Box<dyn Iterator<Item = T>>;

/// The closure of a `DrainFilter`.
type Filter<'a, T> = Box<dyn FnMut(&mut T) -> bool + 'a>;

macro_rules! vecs {
    ($($inline:literal $vec:ident $into_iter:ident $drain:ident $filter:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(methods = [.., from_const_with_len_unchecked], traits = [ByHand, IntoIterator, From, FromIterator, Extend], with = [get(I = usize), extend(iter = _), extend(iter = Asked)]))]
        pub type $vec<T: PartialEq> = upstream::SmallVec<[T; $inline]>;
        #[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
        pub type $into_iter<T: PartialEq> = upstream::IntoIter<[T; $inline]>;
        #[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
        pub type $drain<'a, T: PartialEq> = upstream::Drain<'a, [T; $inline]>;
        #[cfg_attr(blood, blood::expose)]
        pub type $filter<'a, T: PartialEq> = upstream::DrainFilter<'a, [T; $inline], Filter<'a, T>>;
    )*};
}

vecs! {
    0 SmallVec0 IntoIter0 Drain0 DrainFilter0
    1 SmallVec1 IntoIter1 Drain1 DrainFilter1
    2 SmallVec2 IntoIter2 Drain2 DrainFilter2
    3 SmallVec3 IntoIter3 Drain3 DrainFilter3
    4 SmallVec4 IntoIter4 Drain4 DrainFilter4
    5 SmallVec5 IntoIter5 Drain5 DrainFilter5
    8 SmallVec8 IntoIter8 Drain8 DrainFilter8
    16 SmallVec16 IntoIter16 Drain16 DrainFilter16
}

#[cfg_attr(blood, blood::expose(methods = [from_vec, len, as_slice]))]
pub type SmallVec32<T: PartialEq> = upstream::SmallVec<[T; 32]>;
#[cfg_attr(blood, blood::expose(methods = [from_elem, len, as_slice]))]
pub type SmallVec128<T: PartialEq> = upstream::SmallVec<[T; 128]>;
#[cfg_attr(blood, blood::expose(traits = [From], methods = [from_array, len, as_slice]))]
pub type U8s128 = upstream::SmallVec<[u8; 128]>;
#[cfg_attr(blood, blood::expose(methods = [default]))]
pub type SmallVec987<T: PartialEq> = upstream::SmallVec<[T; 987]>;

/// What is there only for some types of elements needs a type of Rust's for them.
macro_rules! of_numbers {
    ($($of:ty, $inline:literal $vec:ident $filter:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [ByHand, FromIterator, Extend, ExtendFromSlice], methods = [
            new, from_slice, from_vec, from_iter, push, pop, remove, len, is_empty, spilled, as_slice, capacity, retain,
            dedup, resize, insert_from_slice, extend_from_slice, extend_from_slice_, drain_filter, extend,
            from_buf, from_buf_and_len,
        ]))]
        pub type $vec = upstream::SmallVec<[$of; $inline]>;
        #[cfg_attr(blood, blood::expose)]
        pub type $filter<'a> = upstream::DrainFilter<'a, [$of; $inline], Filter<'a, $of>>;
    )*};
}

of_numbers! {
    u8, 8 U8s8 DrainFilterU8s8
    i32, 3 I32s3 DrainFilterI32s3
    i32, 5 I32s5 DrainFilterI32s5
    i32, 8 I32s8 DrainFilterI32s8
    i32, 16 I32s16 DrainFilterI32s16
}

#[cfg_attr(blood, blood::expose(traits = [Write, ByHand, FromIterator, Extend]))]
pub type U8s2 = upstream::SmallVec<[u8; 2]>;
#[cfg_attr(blood, blood::expose)]
pub type DrainFilterU8s2<'a> = upstream::DrainFilter<'a, [u8; 2], Filter<'a, u8>>;
#[cfg_attr(blood, blood::expose(traits = [IntoIterator, ByHand, From, FromIterator, Extend, AsRef, Borrow]))]
pub type U32s2 = upstream::SmallVec<[u32; 2]>;
#[cfg_attr(blood, blood::expose)]
pub type DrainFilterU32s2<'a> = upstream::DrainFilter<'a, [u32; 2], Filter<'a, u32>>;
#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
pub type IntoU32s2 = upstream::IntoIter<[u32; 2]>;
#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
pub type DrainU32s2<'a> = upstream::Drain<'a, [u32; 2]>;
#[cfg_attr(blood, blood::expose(traits = [Format]))]
pub type I32s2 = upstream::SmallVec<[i32; 2]>;

/// Serde, in the format of the crate's test.
pub trait Format: Sized {
    /// By hand: crate-serde.
    fn to_bincode(&self, limit: u64) -> Result<Vec<u8>, bincode::Error>;
    /// By hand: crate-serde.
    fn from_bincode(bytes: &[u8]) -> Result<Self, bincode::Error>;
}

impl Format for I32s2 {
    fn to_bincode(&self, limit: u64) -> Result<Vec<u8>, bincode::Error> {
        #[allow(deprecated)]
        bincode::config().limit(limit).serialize(self)
    }
    fn from_bincode(bytes: &[u8]) -> Result<Self, bincode::Error> {
        bincode::deserialize(bytes)
    }
}

/// `append` of one with another number of inline elements.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn append<T: PartialEq>(to: &mut SmallVec16<T>, other: &mut SmallVec32<T>) {
    to.append(other)
}

/// `ExtendFromSlice::extend_from_slice`, for a `Vec` that is empty before.
///
/// By hand: impls-for-std.
#[cfg_attr(blood, blood::visible)]
pub fn trait_vec_extend_from_slice(slice: &[u8]) -> Vec<u8> {
    let mut to = Vec::new();
    ExtendFromSlice::extend_from_slice(&mut to, slice);
    to
}
