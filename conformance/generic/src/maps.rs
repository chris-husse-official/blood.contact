//! Maps and heaps, whose methods ask something of the keys.

use crate::Queue;
use std::collections::{BTreeMap, BinaryHeap, HashMap, btree_map, hash_map::DefaultHasher};
use std::hash::{BuildHasherDefault, Hash};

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

/// The largest value first. `u64` and `i32` are kept as themselves, here and in every container that gets its values.
#[cfg_attr(blood, blood::expose(exact = [u64, i32]))]
pub type Heap<T: Ord> = BinaryHeap<T>;

/// So a queue keeps them like that, too.
#[cfg_attr(blood, blood::visible)]
pub fn queued<T: Ord>(heap: Heap<T>) -> Queue<T> {
    heap.into_sorted_vec().into()
}

/// The same with two type parameters, of which each can be a number or something else.
#[cfg_attr(blood, blood::expose(exact = [u64, i32], methods = [new, insert, get, get_mut, remove, len]))]
pub type Few<K: Hash + Eq, V> = HashMap<K, V>;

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

/// A map that can be compared, and what puts a value into it without asking that it can be: `entry` is left out.
#[cfg_attr(blood, blood::expose)]
pub type Ledger<K: Hash + Eq, V: PartialEq> = HashMap<K, V, BuildHasherDefault<DefaultHasher>>;
#[cfg_attr(blood, blood::expose)]
pub type LedgerEntry<'a, K: Hash + Eq, V> = std::collections::hash_map::Entry<'a, K, V>;
