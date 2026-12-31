//! Maps and heaps, whose methods ask something of the keys.

use std::collections::{BTreeMap, BinaryHeap, btree_map};
use std::hash::Hash;

/// `insert` needs `Hash` and `Eq`. With `Ord`, Blood also gets what sorts.
#[cfg_attr(blood, blood::expose)]
pub type Table<K: Hash + Eq + Ord, V> = indexmap::IndexMap<K, V>;

#[cfg_attr(blood, blood::expose)]
pub type Entries<'a, K, V> = indexmap::map::Iter<'a, K, V>;

#[cfg_attr(blood, blood::expose)]
pub type Keys<'a, K, V> = indexmap::map::Keys<'a, K, V>;

#[cfg_attr(blood, blood::expose)]
pub type Sorted<K: Ord, V> = BTreeMap<K, V>;

#[cfg_attr(blood, blood::expose)]
pub type InOrder<'a, K, V> = btree_map::Iter<'a, K, V>;

/// The largest value first. `u64` and `i32` are kept as themselves, here and in every other container.
#[cfg_attr(blood, blood::expose(exact = [u64, i32]))]
pub type Heap<T: Ord> = BinaryHeap<T>;

/// How many bytes Rust has for each value.
#[cfg_attr(blood, blood::visible)]
pub fn width<T: Ord>(_: &Heap<T>) -> usize {
    size_of::<T>()
}

/// Forgets what nobody has asked for lately.
#[cfg_attr(blood, blood::expose)]
pub type Cache<K: Hash + Eq, V> = lru::LruCache<K, V>;

/// `LruCache::new` takes a `NonZero<usize>`.
#[cfg_attr(blood, blood::visible)]
pub fn cache<K: Hash + Eq, V>(room: usize) -> Cache<K, V> {
    Cache::new(room.max(1).try_into().expect("it is not 0"))
}

#[cfg_attr(blood, blood::expose)]
pub type Between<'a, K, V> = btree_map::Range<'a, K, V>;

/// The entries from `from` up to, but without, `to`.
#[cfg_attr(blood, blood::visible)]
pub fn between<K: Ord, V>(map: &Sorted<K, V>, from: K, to: K) -> Between<'_, K, V> {
    map.range(from..to)
}

/// The place for a key, whether or not it has a value.
#[cfg_attr(blood, blood::expose)]
pub type Entry<'a, K: Hash + Eq, V> = indexmap::map::Entry<'a, K, V>;

#[cfg_attr(blood, blood::expose)]
pub type Changing<'a, K, V> = indexmap::map::IterMut<'a, K, V>;

#[cfg_attr(blood, blood::expose)]
pub type EachOf<'a, T> = std::collections::vec_deque::IterMut<'a, T>;
