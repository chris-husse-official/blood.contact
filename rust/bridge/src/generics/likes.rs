//! Lookups by what is only like a key: `K: Borrow<Q>` of std's maps, and an `Equivalent<K>` as indexmap has it.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, RandomState};

/// Equal to a `K`, and with the same hash.
pub trait Equal<K: ?Sized> {
    fn equal(&self, key: &K) -> bool;
}

impl<Q: ?Sized + Eq, K: ?Sized + Borrow<Q>> Equal<K> for Q {
    fn equal(&self, key: &K) -> bool {
        self == key.borrow()
    }
}

/// A list that compares hashes first.
#[cfg_attr(blood, blood::expose(with = [
    find(Q = _), find(Q = like), find_from_the_key(Q = _), find_from_the_key(Q = like),
]))]
pub type Ring<K: Hash + Eq, V> = Rings<K, V>;

pub struct Rings<K, V> {
    hasher: RandomState,
    all: Vec<(K, V)>,
}

impl<K: Hash + Eq, V> Rings<K, V> {
    pub fn new() -> Self {
        Rings { hasher: RandomState::new(), all: Vec::new() }
    }

    pub fn push(&mut self, key: K, value: V) {
        self.all.push((key, value))
    }

    pub fn find<Q: ?Sized + Hash + Equal<K>>(&self, key: &Q) -> Option<&V> {
        let hash = self.hasher.hash_one(key);
        self.all.iter().find(|(k, _)| self.hasher.hash_one(k) == hash && key.equal(k)).map(|(_, value)| value)
    }

    /// The key is asked here, and not what is like it. That one is equal to itself.
    pub fn find_from_the_key<Q: ?Sized + Hash + Eq>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let hash = self.hasher.hash_one(key);
        let is_it = |k: &K| k.borrow() == key && k.borrow() == k.borrow() && self.hasher.hash_one(k.borrow()) == hash;
        self.all.iter().find(|(k, _)| key == key && is_it(k)).map(|(_, value)| value)
    }
}

/// A free function with such a bound.
#[cfg_attr(blood, blood::expose(with = [is_in(Q = _), is_in(Q = like)]))]
pub use plainlib::is_in;

/// Keys that are `Copy` are other types to Rust.
#[cfg_attr(blood, blood::expose(with = [has(Q = like)]))]
pub type PlotsOf<K: Hash + Eq + Copy, V> = Plots<K, V>;

pub struct Plots<K, V>(HashMap<K, V>);

impl<K: Hash + Eq + Copy, V> Plots<K, V> {
    pub fn new() -> Self {
        Plots(HashMap::new())
    }

    pub fn add(&mut self, key: K, value: V) {
        self.0.insert(key, value);
    }

    pub fn has<Q: ?Sized + Hash + Eq>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.0.contains_key(key)
    }
}
