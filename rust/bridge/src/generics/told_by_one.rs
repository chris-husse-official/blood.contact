//! A `&mut` of an object beside a closure that is given something with the same type parameter: only the object says what it is.

use std::collections::{BTreeMap, btree_map};
use std::hash::Hash;

/// Keeps a value, and lends itself to be changed.
#[cfg_attr(blood, blood::visible)]
pub struct Oracle<T> {
    value: T,
    asked: usize,
}

impl<T> Oracle<T> {
    pub fn new(value: T) -> Self {
        Oracle { value, asked: 0 }
    }
    pub fn asked(&self) -> usize {
        self.asked
    }
    pub fn itself(&mut self) -> &mut Oracle<T> {
        self.asked += 1;
        self
    }
}

/// Comes to a [`Oracle`] with a value of the same type.
#[cfg_attr(blood, blood::visible)]
pub struct Seeker<T>(T);

impl<T> Seeker<T> {
    pub fn value(&self) -> &T {
        &self.0
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn oracle_ask<T: Clone>(oracle: &mut Oracle<T>, f: impl Fn(Seeker<T>) -> usize) -> usize {
    oracle.asked += 1;
    f(Seeker(oracle.value.clone()))
}

/// A map whose keys have more than its entry asks for. Nothing puts a key into an entry, so it crosses all the same.
#[cfg_attr(blood, blood::visible)]
pub struct Roster<K: Ord + Hash, V>(BTreeMap<K, V>);

impl<K: Ord + Hash, V> Roster<K, V> {
    pub fn new() -> Self {
        Roster(BTreeMap::new())
    }
    pub fn entry(&mut self, key: K) -> RosterEntry<'_, K, V> {
        self.0.entry(key)
    }
    pub fn get(&self, key: &K) -> Option<&V> {
        self.0.get(key)
    }
}

#[cfg_attr(blood, blood::expose)]
pub type RosterEntry<'a, K: Ord, V> = btree_map::Entry<'a, K, V>;
