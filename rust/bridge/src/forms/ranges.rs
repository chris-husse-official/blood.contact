//! Parameters for which Blood makes no choice: any range, and anything that can be gone through.

use std::collections::BTreeMap;
use std::ops::{Bound, RangeBounds};
pub use std::iter::Iterator;
use std::vec;

pub struct Row<T>(Vec<T>);

#[cfg_attr(blood, blood::expose)]
pub type Line<T> = Row<T>;

#[cfg_attr(blood, blood::expose)]
pub type FormTaken<'a, T> = vec::Drain<'a, T>;

impl<T> Row<T> {
    pub fn of(values: impl IntoIterator<Item = T>) -> Self {
        Row(values.into_iter().collect())
    }
    pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> FormTaken<'_, T> {
        self.0.drain(range)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// Gives the range back, as it came.
    pub fn same(&self, range: impl RangeBounds<usize>) -> (Bound<usize>, Bound<usize>) {
        (range.start_bound().cloned(), range.end_bound().cloned())
    }
}

/// `collect` gives a list.
#[cfg_attr(blood, blood::expose(traits = [Iterator], methods = [next, collect]))]
pub type Each<T> = vec::IntoIter<T>;

impl<T> IntoIterator for Row<T> {
    type Item = T;
    type IntoIter = vec::IntoIter<T>;
    fn into_iter(self) -> vec::IntoIter<T> {
        self.0.into_iter()
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn each<T>(line: Line<T>) -> Each<T> {
    line.into_iter()
}

/// A range of keys.
#[cfg_attr(blood, blood::visible)]
pub fn between<K: Ord + Clone, V: Clone>(map: &Sorted<K, V>, range: impl RangeBounds<K>) -> Vec<V> {
    map.range(range).map(|(_, v)| v.clone()).collect()
}

/// `range` itself has a parameter for what the keys can be looked up by.
#[cfg_attr(blood, blood::expose(methods = [new, insert, range]))]
pub type Sorted<K: Ord, V> = BTreeMap<K, V>;

#[cfg_attr(blood, blood::expose)]
pub type Between<'a, K: Ord, V> = std::collections::btree_map::Range<'a, K, V>;

/// A bound alone, and one that may be missing.
#[cfg_attr(blood, blood::visible)]
pub fn next_bound(at: Bound<u8>) -> Bound<u8> {
    match at {
        Bound::Included(x) => Bound::Excluded(x),
        Bound::Excluded(_) => Bound::Unbounded,
        Bound::Unbounded => Bound::Included(0),
    }
}

/// A value of Blood's in it, both ways, and through a closure.
#[cfg_attr(blood, blood::visible)]
pub fn changed<T>(at: Option<Bound<T>>, f: impl FnOnce(Bound<T>) -> Bound<T>) -> Option<Bound<T>> {
    at.map(f)
}
