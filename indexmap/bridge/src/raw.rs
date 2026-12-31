//! `raw_entry_v1`: entries found by a hash that the caller has.

use crate::map::IndexMap;
use std::hash::{BuildHasher, Hash, RandomState};
use upstream::map::raw_entry_v1 as raw;
use upstream::map::raw_entry_v1::RawEntryApiV1;

#[cfg_attr(blood, blood::expose)]
pub type RawEntryBuilder<'a, K: Hash + Eq + Ord, V: PartialEq> = raw::RawEntryBuilder<'a, K, V, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type RawEntryBuilderMut<'a, K: Hash + Eq + Ord, V: PartialEq> = raw::RawEntryBuilderMut<'a, K, V, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type RawEntryMut<'a, K: Hash + Eq + Ord, V: PartialEq> = raw::RawEntryMut<'a, K, V, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type RawOccupiedEntryMut<'a, K: Hash + Eq + Ord, V: PartialEq> = raw::RawOccupiedEntryMut<'a, K, V, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type RawVacantEntryMut<'a, K: Hash + Eq + Ord, V: PartialEq> = raw::RawVacantEntryMut<'a, K, V, RandomState>;

/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn raw_entry_v1<K: Hash + Eq + Ord, V: PartialEq>(map: &IndexMap<K, V>) -> RawEntryBuilder<'_, K, V> {
    map.raw_entry_v1()
}

/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn raw_entry_mut_v1<K: Hash + Eq + Ord, V: PartialEq>(
    map: &mut IndexMap<K, V>,
) -> RawEntryBuilderMut<'_, K, V> {
    map.raw_entry_mut_v1()
}

/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn hash_one<K: Hash + Eq + Ord, V: PartialEq>(map: &IndexMap<K, V>, key: &K) -> u64 {
    map.hasher().hash_one(key)
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn raw_occupied<K: Hash + Eq + Ord, V: PartialEq>(entry: RawEntryMut<'_, K, V>) -> Option<RawOccupiedEntryMut<'_, K, V>> {
    if let raw::RawEntryMut::Occupied(entry) = entry { Some(entry) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn raw_vacant<K: Hash + Eq + Ord, V: PartialEq>(entry: RawEntryMut<'_, K, V>) -> Option<RawVacantEntryMut<'_, K, V>> {
    if let raw::RawEntryMut::Vacant(entry) = entry { Some(entry) } else { None }
}
