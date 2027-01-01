//! The feature `rayon`: iterators whose items are shared out among threads.

use crate::map::IndexMap;
use crate::set::IndexSet;
use rayon::iter::{Enumerate, IntoParallelIterator, IntoParallelRefIterator, ParallelExtend};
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
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type MapIntoParIter<K, V> = map::rayon::IntoParIter<K, V>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each, enumerate], traits = [ParallelIterator, IndexedParallelIterator]))]
pub type SetParIter<'a, T> = set::rayon::ParIter<'a, T>;
#[cfg_attr(blood, blood::expose(methods = [for_each], traits = [ParallelIterator]))]
pub type EnumeratedSetParIter<'a, T> = Enumerate<SetParIter<'a, T>>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type SetIntoParIter<T: Hash + Eq + Ord> = set::rayon::IntoParIter<T>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParDifference<'a, T> = set::rayon::ParDifference<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParSymmetricDifference<'a, T> = set::rayon::ParSymmetricDifference<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParIntersection<'a, T> = set::rayon::ParIntersection<'a, T, RandomState, RandomState>;
#[cfg_attr(blood, blood::expose(methods = [count, for_each], traits = [ParallelIterator]))]
pub type ParUnion<'a, T> = set::rayon::ParUnion<'a, T, RandomState, RandomState>;

/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn set_par_iter<T: Hash + Eq + Ord + Send + Sync>(set: &IndexSet<T>) -> SetParIter<'_, T> {
    set.par_iter()
}

/// By hand: list-of-pairs.
#[cfg_attr(blood, blood::visible)]
pub fn map_from_par_iter<K: Hash + Eq + Ord + Send + Sync, V: PartialEq + Send + Sync>(keys: Vec<K>, values: Vec<V>) -> IndexMap<K, V> {
    keys.into_par_iter().zip(values).collect()
}

/// By hand: list-of-pairs.
#[cfg_attr(blood, blood::visible)]
pub fn map_par_extend<K: Hash + Eq + Ord + Send + Sync, V: PartialEq + Send + Sync>(
    map: &mut IndexMap<K, V>,
    keys: Vec<K>,
    values: Vec<V>,
) {
    map.par_extend(keys.into_par_iter().zip(values));
}

/// By hand: list-of-pairs.
#[cfg_attr(blood, blood::visible)]
pub fn map_into_par_iter_collect<K: Hash + Eq + Ord + Send + Sync, V: PartialEq + Send + Sync>(map: IndexMap<K, V>) -> (Vec<K>, Vec<V>) {
    map.into_par_iter().unzip()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn set_par_extend<T: Hash + Eq + Ord + Send + Sync>(set: &mut IndexSet<T>, values: Vec<T>) {
    set.par_extend(values);
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn set_into_par_iter_collect<T: Hash + Eq + Ord + Send + Sync>(set: IndexSet<T>) -> Vec<T> {
    set.into_par_iter().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn set_from_par_iter<T: Hash + Eq + Ord + Send + Sync>(values: SetIntoParIter<T>) -> IndexSet<T> {
    values.collect()
}

/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn set_into_par_iter<T: Hash + Eq + Ord + Send + Sync>(set: IndexSet<T>) -> SetIntoParIter<T> {
    set.into_par_iter()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn par_keys_collect<K: Clone + Send + Sync, V: Sync>(keys: ParKeys<'_, K, V>) -> Vec<K> {
    keys.cloned().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn par_values_collect<K: Sync, V: Clone + Send + Sync>(values: ParValues<'_, K, V>) -> Vec<V> {
    values.cloned().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn par_difference_collect<T: Hash + Eq + Send + Sync + Clone>(values: ParDifference<'_, T>) -> Vec<T> {
    values.cloned().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn par_symmetric_difference_collect<T: Hash + Eq + Send + Sync + Clone>(
    values: ParSymmetricDifference<'_, T>,
) -> Vec<T> {
    values.cloned().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn par_intersection_collect<T: Hash + Eq + Send + Sync + Clone>(values: ParIntersection<'_, T>) -> Vec<T> {
    values.cloned().collect()
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn par_union_collect<T: Hash + Eq + Send + Sync + Clone>(values: ParUnion<'_, T>) -> Vec<T> {
    values.cloned().collect()
}
