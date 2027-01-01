//! Traits with parameters, each with the `impl`s that fit.

use std::collections::BTreeSet;
pub use std::hash::BuildHasher;
use std::hash::RandomState;
pub use std::iter::{Extend, FromIterator, IntoIterator};
pub use std::ops::{BitAnd, BitOr, Index, IndexMut, Neg};

/// Two borrows, a list, and more of the same.
#[cfg_attr(blood, blood::expose(traits = [BitAnd, BitOr, FromIterator, Extend]))]
pub type Bag<T: Ord + Clone> = BTreeSet<T>;

/// A list with names.
pub struct Names<V> {
    keys: Vec<String>,
    values: Vec<V>,
}

#[cfg_attr(blood, blood::expose(traits = [Index, IndexMut, From, FromIterator, Extend, Look, Neg]))]
pub type Named<V> = Names<V>;

impl<V> Names<V> {
    pub fn len(&self) -> usize {
        self.keys.len()
    }
}

impl<V> Index<usize> for Names<V> {
    type Output = V;
    fn index(&self, index: usize) -> &V {
        &self.values[index]
    }
}

impl<V> IndexMut<usize> for Names<V> {
    fn index_mut(&mut self, index: usize) -> &mut V {
        &mut self.values[index]
    }
}

impl<V> Index<&str> for Names<V> {
    type Output = V;
    fn index(&self, key: &str) -> &V {
        &self.values[self.keys.iter().position(|k| k == key).expect("no such key")]
    }
}

pub use std::convert::From;

impl<V> From<Vec<V>> for Names<V> {
    fn from(values: Vec<V>) -> Self {
        Names { keys: (0..values.len()).map(|i| i.to_string()).collect(), values }
    }
}

impl<V> From<State> for Names<V> {
    fn from(_: State) -> Self {
        Names { keys: Vec::new(), values: Vec::new() }
    }
}

impl<V> FromIterator<(String, V)> for Names<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(all: I) -> Self {
        let (keys, values) = all.into_iter().unzip();
        Names { keys, values }
    }
}

impl<V> Extend<(String, V)> for Names<V> {
    fn extend<I: IntoIterator<Item = (String, V)>>(&mut self, all: I) {
        for (key, value) in all {
            self.keys.push(key);
            self.values.push(value);
        }
    }
}

/// For a borrow alone: how long it is, below zero.
impl<V> Neg for &Names<V> {
    type Output = i64;
    fn neg(self) -> i64 {
        -(self.len() as i64)
    }
}

/// A trait of the crate itself, with the parameter of the type, and with a lifetime.
pub trait Look<'a, V> {
    fn look(&'a self) -> Option<&'a V>;
}

impl<'a, V: 'a> Look<'a, V> for Names<V> {
    fn look(&'a self) -> Option<&'a V> {
        self.values.last()
    }
}

/// What makes the numbers of keys.
#[cfg_attr(blood, blood::expose(methods = [hash_one], traits = [BuildHasher]))]
pub type State = RandomState;

#[cfg_attr(blood, blood::visible)]
pub fn state() -> State {
    RandomState::new()
}
