use std::hash::{Hash, RandomState};
use std::ops::RangeBounds;
use std::vec;
use upstream::set;
pub use rayon::iter::{FromParallelIterator, IntoParallelIterator, IntoParallelRefIterator, ParallelExtend};
pub use std::cmp::PartialEq;
pub use std::iter::{Extend, FromIterator, IntoIterator};
pub use std::ops::{BitAnd, BitOr, BitXor, Index, Sub};
pub use upstream::set::MutableValues;

#[cfg_attr(blood, blood::expose(traits = [
    MutableValues, IntoIterator, FromIterator, Extend, Index, BitAnd, BitOr, BitXor, Sub,
    IntoParallelIterator, IntoParallelRefIterator, FromParallelIterator, ParallelExtend,
]))]
pub type IndexSet<T: Hash + Eq + Ord> = upstream::IndexSet<T>;

/// The words of a text of Blood, where they are in it.
#[cfg_attr(blood, blood::expose(methods = [len, first, last, get_index, iter, duplicate, eq]))]
pub type Words<'t> = upstream::IndexSet<&'t str>;

#[cfg_attr(blood, blood::expose)]
pub type EachWord<'a, 't> = set::Iter<'a, &'t str>;

/// The different words of `text`, in the order in which they come.
///
/// By hand: borrowed-values.
#[cfg_attr(blood, blood::visible)]
pub fn words(text: &str) -> Words<'_> {
    text.split_whitespace().collect()
}

/// The same with another hasher.
#[cfg_attr(blood, blood::expose(methods = [default, insert, iter, len, from_iter], traits = [FromIterator]))]
pub type FnvSet<T: Hash + Eq + Ord> = upstream::IndexSet<T, fnv::FnvBuildHasher>;

/// A slice has no size of its own: Blood has a borrow of one, or its box.
#[cfg_attr(blood, blood::expose(traits = [Index, PartialEq]))]
pub type SetSlice<'a, T: Hash + Eq + Ord> = &'a set::Slice<T>;
#[cfg_attr(blood, blood::expose(traits = [Index, IntoIterator]))]
pub type SetBoxedSlice<T: Hash + Eq + Ord> = Box<set::Slice<T>>;

#[cfg_attr(blood, blood::expose)]
pub type SetIter<'a, T> = set::Iter<'a, T>;
#[cfg_attr(blood, blood::expose)]
pub type SetIntoIter<T> = set::IntoIter<T>;
#[cfg_attr(blood, blood::expose)]
pub type SetDrain<'a, T: Hash + Eq + Ord> = set::Drain<'a, T>;
#[cfg_attr(blood, blood::expose)]
pub type SetSplice<'a, T: Hash + Eq + Ord> = set::Splice<'a, vec::IntoIter<T>, T, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type Difference<'a, T: Hash + Eq> = set::Difference<'a, T, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type SymmetricDifference<'a, T: Hash + Eq> = set::SymmetricDifference<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type Intersection<'a, T: Hash + Eq> = set::Intersection<'a, T, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type Union<'a, T: Hash + Eq> = set::Union<'a, T, RandomState>;

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn set_eq_fnv<T: Hash + Eq + Ord>(a: &IndexSet<T>, b: &FnvSet<T>) -> bool {
    a == b
}

/// Takes no more than `most`, and drops the iterator then.
///
/// By hand: closure-in-type.
#[cfg_attr(blood, blood::visible)]
pub fn set_extract_if<T: Hash + Eq + Ord>(
    set: &mut IndexSet<T>,
    range: impl RangeBounds<usize>,
    most: usize,
    pred: impl FnMut(&T) -> bool,
) -> Vec<T> {
    set.extract_if(range, pred).take(most).collect()
}

/// Whether two slices are the same place, as `std::ptr::eq` says it.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn is_same_set_slice<T: Hash + Eq + Ord>(a: SetSlice<'_, T>, b: SetSlice<'_, T>) -> bool {
    std::ptr::eq(a, b)
}
