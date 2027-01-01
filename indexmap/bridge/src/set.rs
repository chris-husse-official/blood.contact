use crate::{Bound, Missing};
use std::cmp::Ordering;
use std::hash::{Hash, RandomState};
use std::ops::{BitAnd, BitOr, BitXor, Sub};
use std::vec;
use upstream::set;
pub use std::iter::IntoIterator;
pub use upstream::set::MutableValues;

#[cfg_attr(blood, blood::expose(traits = [MutableValues, IntoIterator]))]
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
#[cfg_attr(blood, blood::expose(methods = [default, insert, iter, len]))]
pub type FnvSet<T: Hash + Eq + Ord> = upstream::IndexSet<T, fnv::FnvBuildHasher>;

#[cfg_attr(blood, blood::expose)]
pub type SetIter<'a, T> = set::Iter<'a, T>;
#[cfg_attr(blood, blood::expose)]
pub type SetIntoIter<T> = set::IntoIter<T>;
#[cfg_attr(blood, blood::expose)]
pub type SetDrain<'a, T> = set::Drain<'a, T>;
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

/// By hand: std-collections.
#[cfg_attr(blood, blood::visible)]
pub fn set_from<T: Hash + Eq + Ord>(values: Vec<T>) -> IndexSet<T> {
    values.into_iter().collect()
}

/// By hand: std-collections.
#[cfg_attr(blood, blood::visible)]
pub fn fnv_set_from<T: Hash + Eq + Ord>(values: Vec<T>) -> FnvSet<T> {
    values.into_iter().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn set_extend<T: Hash + Eq + Ord>(set: &mut IndexSet<T>, values: Vec<T>) {
    set.extend(values);
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn set_at<T: Hash + Eq + Ord>(set: &IndexSet<T>, index: usize) -> &T {
    &set[index]
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn set_and<T: Hash + Eq + Ord + Clone>(a: &IndexSet<T>, b: &IndexSet<T>) -> IndexSet<T> {
    a.bitand(b)
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn set_or<T: Hash + Eq + Ord + Clone>(a: &IndexSet<T>, b: &IndexSet<T>) -> IndexSet<T> {
    a.bitor(b)
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn set_xor<T: Hash + Eq + Ord + Clone>(a: &IndexSet<T>, b: &IndexSet<T>) -> IndexSet<T> {
    a.bitxor(b)
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn set_sub<T: Hash + Eq + Ord + Clone>(a: &IndexSet<T>, b: &IndexSet<T>) -> IndexSet<T> {
    a.sub(b)
}

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn set_eq_fnv<T: Hash + Eq + Ord>(a: &IndexSet<T>, b: &FnvSet<T>) -> bool {
    a == b
}

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn set_append<T: Hash + Eq + Ord>(set: &mut IndexSet<T>, other: &mut IndexSet<T>) {
    set.append(other);
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn set_drain<T: Hash + Eq + Ord>(set: &mut IndexSet<T>, from: Bound, to: Bound) -> SetDrain<'_, T> {
    set.drain((from, to))
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn set_splice<T: Hash + Eq + Ord>(
    set: &mut IndexSet<T>,
    from: Bound,
    to: Bound,
    values: Vec<T>,
) -> SetSplice<'_, T> {
    set.splice((from, to), values)
}

/// Takes no more than `most`, and drops the iterator then.
///
/// By hand: closure-in-type.
#[cfg_attr(blood, blood::visible)]
pub fn set_extract_if<T: Hash + Eq + Ord>(
    set: &mut IndexSet<T>,
    from: Bound,
    to: Bound,
    most: usize,
    pred: impl FnMut(&T) -> bool,
) -> Vec<T> {
    set.extract_if((from, to), pred).take(most).collect()
}

/// The old value, or where the new one is already, with that value.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn set_replace_index<T: Hash + Eq + Ord>(
    set: &mut IndexSet<T>,
    index: usize,
    value: T,
) -> (Option<T>, Option<(usize, T)>) {
    match set.replace_index(index, value) {
        Ok(old) => (Some(old), None),
        Err(there) => (None, Some(there)),
    }
}

/// By hand: scalar-error.
#[cfg_attr(blood, blood::visible)]
pub fn set_binary_search<T: Hash + Eq + Ord>(set: &IndexSet<T>, value: &T) -> Result<usize, Missing> {
    set.binary_search(value).map_err(|at| Missing { at })
}

/// By hand: scalar-error.
#[cfg_attr(blood, blood::visible)]
pub fn set_binary_search_by<T: Hash + Eq + Ord>(
    set: &IndexSet<T>,
    f: impl FnMut(&T) -> Ordering,
) -> Result<usize, Missing> {
    set.binary_search_by(f).map_err(|at| Missing { at })
}

/// By hand: scalar-error.
#[cfg_attr(blood, blood::visible)]
pub fn set_binary_search_by_key<T: Hash + Eq + Ord, B: Ord>(
    set: &IndexSet<T>,
    key: &B,
    f: impl FnMut(&T) -> B,
) -> Result<usize, Missing> {
    set.binary_search_by_key(key, f).map_err(|at| Missing { at })
}
