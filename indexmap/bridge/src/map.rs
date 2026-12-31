use crate::{Bound, Missing};
use std::cmp::Ordering;
use std::hash::{Hash, RandomState};
use std::iter::Zip;
use std::vec;
use upstream::GetDisjointMutError;
use upstream::map;
pub use std::iter::IntoIterator;
pub use upstream::map::MutableKeys;

#[cfg_attr(blood, blood::expose(traits = [MutableKeys, IntoIterator]))]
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
pub type MapDrain<'a, K, V> = map::Drain<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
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
    map::Splice<'a, Zip<vec::IntoIter<K>, vec::IntoIter<V>>, K, V, RandomState>;

// All types of a family have the bounds of the map, though Rust asks for less here: a value that comes into the map through
// an entry has only the operations that the entry's bounds name, and `eq` of the map would trap on it.
#[cfg_attr(blood, blood::expose)]
pub type Entry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::Entry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type OccupiedEntry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::OccupiedEntry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type VacantEntry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::VacantEntry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type IndexedEntry<'a, K: Hash + Eq + Ord, V: PartialEq> = map::IndexedEntry<'a, K, V>;

/// By hand: list-of-pairs.
#[cfg_attr(blood, blood::visible)]
pub fn map_from<K: Hash + Eq + Ord, V: PartialEq>(keys: Vec<K>, values: Vec<V>) -> IndexMap<K, V> {
    keys.into_iter().zip(values).collect()
}

/// By hand: list-of-pairs.
#[cfg_attr(blood, blood::visible)]
pub fn map_extend<K: Hash + Eq + Ord, V: PartialEq>(map: &mut IndexMap<K, V>, keys: Vec<K>, values: Vec<V>) {
    map.extend(keys.into_iter().zip(values));
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn map_at<'a, K: Hash + Eq + Ord, V: PartialEq>(map: &'a IndexMap<K, V>, key: &K) -> &'a V {
    &map[key]
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn map_at_mut<'a, K: Hash + Eq + Ord, V: PartialEq>(map: &'a mut IndexMap<K, V>, key: &K) -> &'a mut V {
    &mut map[key]
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn map_at_index<K: Hash + Eq + Ord, V: PartialEq>(map: &IndexMap<K, V>, index: usize) -> &V {
    &map[index]
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn map_at_index_mut<K: Hash + Eq + Ord, V: PartialEq>(map: &mut IndexMap<K, V>, index: usize) -> &mut V {
    &mut map[index]
}

/// By hand: operators.
#[cfg_attr(blood, blood::visible)]
pub fn key_at<'k, K, V>(keys: &'k Keys<'_, K, V>, index: usize) -> &'k K {
    &keys[index]
}

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn map_eq_fnv<K: Hash + Eq + Ord, V: PartialEq>(a: &IndexMap<K, V>, b: &FnvMap<K, V>) -> bool {
    a == b
}

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn map_append<K: Hash + Eq + Ord, V: PartialEq>(map: &mut IndexMap<K, V>, other: &mut IndexMap<K, V>) {
    map.append(other);
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn map_drain<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    from: Bound,
    to: Bound,
) -> MapDrain<'_, K, V> {
    map.drain((from, to))
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn map_splice<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    from: Bound,
    to: Bound,
    keys: Vec<K>,
    values: Vec<V>,
) -> MapSplice<'_, K, V> {
    map.splice((from, to), keys.into_iter().zip(values))
}

/// Takes no more than `most`, and drops the iterator then.
///
/// By hand: closure-in-type.
#[cfg_attr(blood, blood::visible)]
pub fn map_extract_if<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    from: Bound,
    to: Bound,
    most: usize,
    pred: impl FnMut(&K, &mut V) -> bool,
) -> (Vec<K>, Vec<V>) {
    map.extract_if((from, to), pred).take(most).unzip()
}

/// The old key, or where the new one is already, with that key.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn map_replace_index<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
    index: usize,
    key: K,
) -> (Option<K>, Option<(usize, K)>) {
    match map.replace_index(index, key) {
        Ok(old) => (Some(old), None),
        Err(there) => (None, Some(there)),
    }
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

/// By hand: scalar-error.
#[cfg_attr(blood, blood::visible)]
pub fn map_binary_search_by<K: Hash + Eq + Ord, V: PartialEq>(
    map: &IndexMap<K, V>,
    f: impl FnMut(&K, &V) -> Ordering,
) -> Result<usize, Missing> {
    map.binary_search_by(f).map_err(|at| Missing { at })
}

/// By hand: scalar-error.
#[cfg_attr(blood, blood::visible)]
pub fn map_binary_search_by_key<K: Hash + Eq + Ord, V: PartialEq, B: Ord>(
    map: &IndexMap<K, V>,
    key: &B,
    f: impl FnMut(&K, &V) -> B,
) -> Result<usize, Missing> {
    map.binary_search_by_key(key, f).map_err(|at| Missing { at })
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

/// By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn indexed_from<K: Hash + Eq + Ord, V: PartialEq>(entry: OccupiedEntry<'_, K, V>) -> IndexedEntry<'_, K, V> {
    entry.into()
}

/// By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn occupied_from<K: Hash + Eq + Ord, V: PartialEq>(entry: IndexedEntry<'_, K, V>) -> OccupiedEntry<'_, K, V> {
    entry.into()
}
