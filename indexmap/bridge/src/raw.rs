//! `raw_entry_v1`: entries found by a hash that the caller has.

pub use std::hash::BuildHasher;
use std::hash::Hash;
use upstream::map::raw_entry_v1 as raw;

/// What a map hashes its keys with.
#[cfg_attr(blood, blood::expose(methods = [hash_one], traits = [BuildHasher]))]
pub use std::hash::RandomState;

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
