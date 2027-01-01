//! The feature `rayon`: iterators whose items are shared out among threads.

use rayon::iter::Enumerate;
pub use rayon::iter::{IndexedParallelIterator, ParallelIterator};
use std::hash::{Hash, RandomState};
use upstream::{map, set};

#[cfg_attr(blood, blood::expose(methods = [count, for_each, enumerate], traits = [ParallelIterator, IndexedParallelIterator]))]
pub type ParKeys<'a, K, V> = map::rayon::ParKeys<'a, K, V>;
#[cfg_attr(blood, blood::expose(methods = [for_each], traits = [ParallelIterator]))]
pub type EnumeratedParKeys<'a, K, V> = Enumerate<ParKeys<'a, K, V>>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParValues<'a, K, V> = map::rayon::ParValues<'a, K, V>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParValuesMut<'a, K, V> = map::rayon::ParValuesMut<'a, K, V>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each, collect], traits = [ParallelIterator]))]
pub type MapIntoParIter<K, V> = map::rayon::IntoParIter<K, V>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each, enumerate], traits = [ParallelIterator, IndexedParallelIterator]))]
pub type SetParIter<'a, T> = set::rayon::ParIter<'a, T>;
#[cfg_attr(blood, blood::expose(methods = [for_each], traits = [ParallelIterator]))]
pub type EnumeratedSetParIter<'a, T> = Enumerate<SetParIter<'a, T>>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each, collect], traits = [ParallelIterator]))]
pub type SetIntoParIter<T: Hash + Eq + Ord> = set::rayon::IntoParIter<T>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParDifference<'a, T> = set::rayon::ParDifference<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParSymmetricDifference<'a, T> = set::rayon::ParSymmetricDifference<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParIntersection<'a, T> = set::rayon::ParIntersection<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParUnion<'a, T> = set::rayon::ParUnion<'a, T, RandomState, RandomState>;

/// By hand: collect-borrows.
#[cfg_attr(blood, blood::visible)]
pub fn par_keys_collect<K: Clone + Send + Sync, V: Sync>(keys: ParKeys<'_, K, V>) -> Vec<K> {
    keys.cloned().collect()
}

/// By hand: collect-borrows.
#[cfg_attr(blood, blood::visible)]
pub fn par_values_collect<K: Sync, V: Clone + Send + Sync>(values: ParValues<'_, K, V>) -> Vec<V> {
    values.cloned().collect()
}

/// By hand: collect-borrows.
#[cfg_attr(blood, blood::visible)]
pub fn par_difference_collect<T: Hash + Eq + Send + Sync + Clone>(values: ParDifference<'_, T>) -> Vec<T> {
    values.cloned().collect()
}

/// By hand: collect-borrows.
#[cfg_attr(blood, blood::visible)]
pub fn par_symmetric_difference_collect<T: Hash + Eq + Send + Sync + Clone>(
    values: ParSymmetricDifference<'_, T>,
) -> Vec<T> {
    values.cloned().collect()
}

/// By hand: collect-borrows.
#[cfg_attr(blood, blood::visible)]
pub fn par_intersection_collect<T: Hash + Eq + Send + Sync + Clone>(values: ParIntersection<'_, T>) -> Vec<T> {
    values.cloned().collect()
}

/// By hand: collect-borrows.
#[cfg_attr(blood, blood::visible)]
pub fn par_union_collect<T: Hash + Eq + Send + Sync + Clone>(values: ParUnion<'_, T>) -> Vec<T> {
    values.cloned().collect()
}
