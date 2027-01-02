//! Generic types of the crate's own with the mark at the type, and no `pub type`.

use std::collections::BTreeMap;

/// Values in a row.
#[derive(Clone, Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Stretch<T>(Vec<T>);

impl<T> Stretch<T> {
    pub fn new() -> Self {
        Stretch(Vec::new())
    }
    pub fn add(&mut self, value: T) {
        self.0.push(value);
    }
    pub fn first(&self) -> Option<&T> {
        self.0.first()
    }
    pub fn first_mut(&mut self) -> Option<&mut T> {
        self.0.first_mut()
    }
    pub fn take(&mut self) -> Option<T> {
        self.0.pop()
    }
    pub fn walk(&self) -> StretchWalk<'_, T> {
        StretchWalk(self.0.iter())
    }
    pub fn each<U>(self, f: impl FnMut(T) -> U) -> Stretch<U> {
        Stretch(self.0.into_iter().map(f).collect())
    }
    /// It needs more than each value has.
    #[cfg_attr(blood, blood::skip)]
    pub fn sort(&mut self)
    where
        T: Ord,
    {
        self.0.sort();
    }
}

/// The values of a [`Stretch`], which it borrows.
#[cfg_attr(blood, blood::visible)]
pub struct StretchWalk<'a, T>(std::slice::Iter<'a, T>);

impl<'a, T> Iterator for StretchWalk<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        self.0.next()
    }
}

/// Two parameters, one of them with a bound.
#[cfg_attr(blood, blood::visible)]
pub struct Almanac<K: Ord, V>(BTreeMap<K, V>);

impl<K: Ord, V> Almanac<K, V> {
    pub fn new() -> Self {
        Almanac(BTreeMap::new())
    }
    pub fn note(&mut self, key: K, value: V) -> Option<V> {
        self.0.insert(key, value)
    }
    pub fn read(&self, key: &K) -> Option<&V> {
        self.0.get(key)
    }
    pub fn into_keys(self) -> Stretch<K> {
        Stretch(self.0.into_keys().collect())
    }
}

/// Public parts, so it is one of Blood's.
#[cfg_attr(blood, blood::visible)]
pub struct Couple<A, B> {
    pub left: A,
    pub right: B,
}

#[cfg_attr(blood, blood::visible)]
pub fn switched<A, B>(of: Couple<A, B>) -> Couple<B, A> {
    Couple { left: of.right, right: of.left }
}

/// The same type for one known type has a name of its own.
#[cfg_attr(blood, blood::expose)]
pub type Counts = Stretch<u64>;

#[cfg_attr(blood, blood::visible)]
pub fn counts_sum(counts: &Counts) -> u64 {
    counts.0.iter().sum()
}
