use std::hash::{Hash, RandomState};
use std::ops::RangeBounds;
use std::vec;
use upstream::GetDisjointMutError;
use upstream::map;
pub use rayon::iter::{FromParallelIterator, IntoParallelIterator, ParallelExtend};
pub use std::cmp::PartialEq;
pub use std::convert::From;
pub use std::iter::{Extend, FromIterator, IntoIterator};
pub use std::ops::{Index, IndexMut};
pub use upstream::map::raw_entry_v1::RawEntryApiV1;
pub use upstream::map::MutableKeys;

#[cfg_attr(blood, blood::expose(traits = [
    MutableKeys, IntoIterator, FromIterator, Extend, Index, IndexMut, RawEntryApiV1,
    IntoParallelIterator, FromParallelIterator, ParallelExtend,
]))]
pub type IndexMap<K: Hash + Eq + Ord, V: PartialEq> = upstream::IndexMap<K, V>;

/// The same with another hasher.
#[cfg_attr(blood, blood::expose(methods = [default, insert, swap_remove, entry, iter, len]))]
pub type FnvMap<K: Hash + Eq + Ord, V: PartialEq> = upstream::IndexMap<K, V, fnv::FnvBuildHasher>;

#[cfg_attr(blood, blood::expose)]
pub type MapIter<'a, K, V> = map::Iter<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type MapIterMut<'a, K, V> = map::IterMut<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type MapIterMut2<'a, K, V> = map::IterMut2<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type MapIntoIter<K, V> = map::IntoIter<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type MapDrain<'a, K: Hash + Eq + Ord, V: PartialEq> = map::Drain<'a, K, V>;
#[cfg_attr(blood, blood::expose(traits = [Index]))]
pub type Keys<'a, K, V> = map::Keys<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type IntoKeys<K, V> = map::IntoKeys<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type Values<'a, K, V> = map::Values<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type ValuesMut<'a, K, V> = map::ValuesMut<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type IntoValues<K, V> = map::IntoValues<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type MapSplice<'a, K: Hash + Eq + Ord, V: PartialEq> =
    map::Splice<'a, vec::IntoIter<(K, V)>, K, V, RandomState>;

/// A slice has no size of its own: Blood has a borrow of one, or its box.
#[cfg_attr(blood, blood::expose(traits = [Index, PartialEq]))]
pub type MapSlice<'a, K: Hash + Eq + Ord, V: PartialEq> = &'a map::Slice<K, V>;
#[cfg_attr(blood, blood::expose(traits = [Index, IndexMut, PartialEq]))]
pub type MapSliceMut<'a, K: Hash + Eq + Ord, V: PartialEq> = &'a mut map::Slice<K, V>;
#[cfg_attr(blood, blood::expose(traits = [Index, IntoIterator]))]
pub type MapBoxedSlice<K: Hash + Eq + Ord, V: PartialEq> = Box<map::Slice<K, V>>;

// All types of a family have the bounds of the map, though Rust asks for less here: a value that comes into the map through
// an entry has only the operations that the entry's bounds name, and `eq` of the map would trap on it.
#[cfg_attr(blood, blood::expose)]
pub type Entry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::Entry<'a, K, V>;
#[cfg_attr(blood, blood::expose(traits = [From]))]
pub type OccupiedEntry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::OccupiedEntry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type VacantEntry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::VacantEntry<'a, K, V>;
#[cfg_attr(blood, blood::expose(traits = [From]))]
pub type IndexedEntry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::IndexedEntry<'a, K, V>;

/// Whether two slices are the same place, as `std::ptr::eq` says it.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn is_same_map_slice<K: Hash + Eq + Ord, V: PartialEq>(a: MapSlice<'_, K, V>, b: MapSlice<'_, K, V>) -> bool {
    std::ptr::eq(a, b)
}

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn map_eq_fnv<K: Hash + Eq + Ord, V: PartialEq>(a: &IndexMap<K, V>, b: &FnvMap<K, V>) -> bool {
    a == b
}

/// Takes no more than `most`, and drops the iterator then.
///
/// By hand: closure-in-type.
#[cfg_attr(blood, blood::visible)]
pub fn map_extract_if<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    range: impl RangeBounds<usize>,
    most: usize,
    pred: impl FnMut(&K, &mut V) -> bool,
) -> Vec<(K, V)> {
    map.extract_if(range, pred).take(most).collect()
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_mut_is_empty<K: Hash + Eq + Ord, V: PartialEq>(map: &mut IndexMap<K, V>) -> bool {
    map.get_disjoint_mut([] as [&K; 0]).is_empty()
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_mut_1<K: Hash + Eq + Ord, V: PartialEq>(map: &mut IndexMap<K, V>, a: K) -> Option<&mut V> {
    let [a] = map.get_disjoint_mut([&a]);
    a
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_mut_2<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    keys: [K; 2],
) -> (Option<&mut V>, Option<&mut V>) {
    map.get_disjoint_mut(keys.each_ref()).into()
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_mut_3<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    keys: [K; 3],
) -> (Option<&mut V>, Option<&mut V>, Option<&mut V>) {
    map.get_disjoint_mut(keys.each_ref()).into()
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_mut_4<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    keys: [K; 4],
) -> (Option<&mut V>, Option<&mut V>, Option<&mut V>, Option<&mut V>) {
    map.get_disjoint_mut(keys.each_ref()).into()
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_indices_mut_is_empty<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
) -> Result<bool, GetDisjointMutError> {
    map.get_disjoint_indices_mut([]).map(|none| none.is_empty())
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_indices_mut_1<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    a: usize,
) -> Result<(&K, &mut V), GetDisjointMutError> {
    map.get_disjoint_indices_mut([a]).map(|[a]| a)
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_indices_mut_2<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    indices: [usize; 2],
) -> Result<(&K, &mut V, &K, &mut V), GetDisjointMutError> {
    map.get_disjoint_indices_mut(indices).map(|[a, b]| (a.0, a.1, b.0, b.1))
}

/// Without the keys: a tuple for Blood has no more than four parts.
///
/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn get_disjoint_indices_mut_3<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    indices: [usize; 3],
) -> Result<(&mut V, &mut V, &mut V), GetDisjointMutError> {
    map.get_disjoint_indices_mut(indices).map(|[a, b, c]| (a.1, b.1, c.1))
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn occupied<K: Hash + Eq + Ord, V: PartialEq>(entry: Entry<'_, K, V>) -> Option<OccupiedEntry<'_, K, V>> {
    if let map::Entry::Occupied(entry) = entry { Some(entry) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn vacant<K: Hash + Eq + Ord, V: PartialEq>(entry: Entry<'_, K, V>) -> Option<VacantEntry<'_, K, V>> {
    if let map::Entry::Vacant(entry) = entry { Some(entry) } else { None }
}
