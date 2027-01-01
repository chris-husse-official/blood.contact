//! `smallvec` for Blood: a name for each of its types with each number of inline elements that the tests use, and a function
//! for what has no such name.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

use std::borrow::Borrow;
use std::ops::Bound;

use upstream::{Array, ExtendFromSlice};

pub use std::io::Write;
pub use std::iter::{DoubleEndedIterator, ExactSizeIterator, IntoIterator};

/// One end of a range.
#[cfg_attr(blood, blood::expose)]
pub type End = Bound<usize>;

/// What a `SmallVec` with any number of inline elements has besides its methods.
pub trait ByHand: Sized {
    type Item;
    type Drain<'a>
    where
        Self: 'a;

    /// `From<[T; N]>`. The list has to have as many as are inline.
    ///
    /// By hand: conversions.
    fn from_array(array: Vec<Self::Item>) -> Self;
    /// `FromIterator`.
    ///
    /// By hand: std-collections.
    fn from_iter(items: Vec<Self::Item>) -> Self;
    /// `Extend`, from an iterator that asks `next`: after a `None`, others may come.
    ///
    /// By hand: trait-parameters.
    fn extend_from(&mut self, next: impl FnMut() -> Option<Self::Item>);
    /// `insert_many`, from an iterator that asks `next`, and says that there are at least `hint`.
    ///
    /// By hand: trait-parameters.
    fn insert_many_hinted(&mut self, index: usize, hint: usize, next: impl FnMut() -> Option<Self::Item>);
    /// `drain` with any range.
    ///
    /// By hand: trait-parameters.
    fn drain_range(&mut self, from: Bound<usize>, to: Bound<usize>) -> Self::Drain<'_>;
    /// `drain_filter`, and everything that it gives.
    ///
    /// By hand: closure-in-type.
    fn drain_filter_all(&mut self, filter: impl FnMut(&mut Self::Item) -> bool) -> Vec<Self::Item>;
    /// `into_inner`: the array, or the `SmallVec` if it has more or fewer.
    ///
    /// By hand: value-in-error.
    fn into_inner_or_self(self) -> (Option<Vec<Self::Item>>, Option<Self>);
    /// That of the slice which a `SmallVec` is, too.
    ///
    /// By hand: deref-methods.
    fn get(&self, index: usize) -> Option<&Self::Item>;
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
    type Drain<'a>
        = upstream::Drain<'a, A>
    where
        A: 'a;

    fn from_array(array: Vec<A::Item>) -> Self {
        assert_eq!(array.len(), A::size(), "as many as are inline");
        let mut array = std::mem::ManuallyDrop::new(array);
        // SAFETY: an `Array` of this size has the layout of as many elements, and the list ends without them.
        Self::from(unsafe { array.as_mut_ptr().cast::<A>().read() })
    }
    fn from_iter(items: Vec<A::Item>) -> Self {
        items.into_iter().collect()
    }
    fn extend_from(&mut self, next: impl FnMut() -> Option<A::Item>) {
        self.extend(std::iter::from_fn(next))
    }
    fn insert_many_hinted(&mut self, index: usize, hint: usize, next: impl FnMut() -> Option<A::Item>) {
        self.insert_many(index, Hinted { next, hint })
    }
    fn drain_range(&mut self, from: Bound<usize>, to: Bound<usize>) -> upstream::Drain<'_, A> {
        self.drain((from, to))
    }
    fn drain_filter_all(&mut self, filter: impl FnMut(&mut A::Item) -> bool) -> Vec<A::Item> {
        self.drain_filter(filter).collect()
    }
    fn into_inner_or_self(self) -> (Option<Vec<A::Item>>, Option<Self>) {
        match self.into_inner() {
            Ok(array) => (Some(upstream::SmallVec::from_buf(array).into_vec()), None),
            Err(vec) => (None, Some(vec)),
        }
    }
    fn get(&self, index: usize) -> Option<&A::Item> {
        self.as_slice().get(index)
    }
}

macro_rules! vecs {
    ($($inline:literal $vec:ident $into_iter:ident $drain:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [ByHand, IntoIterator]))]
        pub type $vec<T: PartialEq> = upstream::SmallVec<[T; $inline]>;
        #[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
        pub type $into_iter<T: PartialEq> = upstream::IntoIter<[T; $inline]>;
        #[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
        pub type $drain<'a, T: PartialEq> = upstream::Drain<'a, [T; $inline]>;
    )*};
}

vecs! {
    0 SmallVec0 IntoIter0 Drain0
    1 SmallVec1 IntoIter1 Drain1
    2 SmallVec2 IntoIter2 Drain2
    3 SmallVec3 IntoIter3 Drain3
    4 SmallVec4 IntoIter4 Drain4
    5 SmallVec5 IntoIter5 Drain5
    8 SmallVec8 IntoIter8 Drain8
    16 SmallVec16 IntoIter16 Drain16
}

#[cfg_attr(blood, blood::expose(methods = [from_vec, len, as_slice]))]
pub type SmallVec32<T: PartialEq> = upstream::SmallVec<[T; 32]>;
#[cfg_attr(blood, blood::expose(traits = [ByHand], methods = [from_array, from_elem, len, as_slice]))]
pub type SmallVec128<T: PartialEq> = upstream::SmallVec<[T; 128]>;
#[cfg_attr(blood, blood::expose(methods = [default]))]
pub type SmallVec987<T: PartialEq> = upstream::SmallVec<[T; 987]>;

/// What is there only for some types of elements needs a type of Rust's for them.
macro_rules! of_numbers {
    ($($of:ty, $inline:literal $vec:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [ByHand], methods = [
            new, from_slice, from_vec, from_iter, push, pop, remove, len, is_empty, spilled, as_slice, capacity, retain,
            dedup, resize, insert_from_slice, extend_from_slice, drain_filter_all, extend_from,
            from_buf, from_buf_and_len,
        ]))]
        pub type $vec = upstream::SmallVec<[$of; $inline]>;
    )*};
}

of_numbers! {
    u8, 8 U8s8
    i32, 3 I32s3
    i32, 5 I32s5
    i32, 8 I32s8
    i32, 16 I32s16
}

#[cfg_attr(blood, blood::expose(traits = [Write, ByHand]))]
pub type U8s2 = upstream::SmallVec<[u8; 2]>;
#[cfg_attr(blood, blood::expose(traits = [IntoIterator, ByHand, Slices]))]
pub type U32s2 = upstream::SmallVec<[u32; 2]>;
#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
pub type IntoU32s2 = upstream::IntoIter<[u32; 2]>;
#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
pub type DrainU32s2<'a> = upstream::Drain<'a, [u32; 2]>;
#[cfg_attr(blood, blood::expose(traits = [Format]))]
pub type I32s2 = upstream::SmallVec<[i32; 2]>;

/// The traits of std for a slice that are generic over its elements.
pub trait Slices {
    /// `From<&[T]>`.
    ///
    /// By hand: conversions.
    fn from_ref(slice: &[u32]) -> Self;
    /// `AsRef`.
    ///
    /// By hand: generic-traits.
    fn as_ref(&self) -> &[u32];
    /// `Borrow`.
    ///
    /// By hand: generic-traits.
    fn borrow(&self) -> &[u32];
}

impl Slices for U32s2 {
    fn from_ref(slice: &[u32]) -> Self {
        slice.into()
    }
    fn as_ref(&self) -> &[u32] {
        AsRef::as_ref(self)
    }
    fn borrow(&self) -> &[u32] {
        Borrow::borrow(self)
    }
}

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

/// By hand: clone-from.
#[cfg_attr(blood, blood::visible)]
pub fn clone_from<T: PartialEq + Clone>(to: &mut SmallVec2<T>, from: &SmallVec2<T>) {
    Clone::clone_from(to, from)
}

/// `append` of one with another number of inline elements.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn append<T: PartialEq>(to: &mut SmallVec16<T>, other: &mut SmallVec32<T>) {
    to.append(other)
}

/// `From<Vec<T>>`.
///
/// By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn small_from_3<T: PartialEq>(vec: Vec<T>) -> SmallVec3<T> {
    vec.into()
}

/// `From<Vec<T>>`.
///
/// By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn small_from_1<T: PartialEq>(vec: Vec<T>) -> SmallVec1<T> {
    vec.into()
}

/// `ExtendFromSlice::extend_from_slice`, for a `SmallVec`.
///
/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn trait_extend_from_slice(to: &mut U8s8, slice: &[u8]) {
    ExtendFromSlice::extend_from_slice(to, slice)
}

/// `ExtendFromSlice::extend_from_slice`, for a `Vec` that is empty before.
///
/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn trait_vec_extend_from_slice(slice: &[u8]) -> Vec<u8> {
    let mut to = Vec::new();
    ExtendFromSlice::extend_from_slice(&mut to, slice);
    to
}
