use std::hash::{Hash, RandomState};
use std::vec;
use upstream::map;
pub use rayon::iter::{FromParallelIterator, IntoParallelIterator, ParallelExtend};
pub use std::cmp::PartialEq;
pub use std::convert::From;
pub use std::iter::{Extend, FromIterator, IntoIterator};
pub use std::ops::{Index, IndexMut};
pub use upstream::map::raw_entry_v1::RawEntryApiV1;
pub use upstream::map::MutableKeys;

/// The other hasher of the crate's tests.
#[cfg_attr(blood, blood::expose(methods = []))]
pub type FnvHash = fnv::FnvBuildHasher;

#[cfg_attr(blood, blood::expose(traits = [
    MutableKeys, IntoIterator, FromIterator, Extend, Index, IndexMut, RawEntryApiV1,
    IntoParallelIterator, FromParallelIterator, ParallelExtend, PartialEq,
], with = [
    eq(S2 = FnvHash), contains_key(Q = _), contains_key(Q = like),
    get_disjoint_mut(N = 0), get_disjoint_mut(N = 1), get_disjoint_mut(N = 2), get_disjoint_mut(N = 3),
    get_disjoint_mut(N = 4), get_disjoint_indices_mut(N = 0), get_disjoint_indices_mut(N = 1),
    get_disjoint_indices_mut(N = 2), get_disjoint_indices_mut(N = 3),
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

/// The closure of an `extract_if` is in its type.
#[cfg_attr(blood, blood::expose)]
pub type MapExtractIf<'a, K: Hash + Eq + Ord, V: PartialEq> =
    map::ExtractIf<'a, K, V, Box<dyn FnMut(&K, &mut V) -> bool + 'a>>;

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
