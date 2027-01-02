//! Traits with type parameters that types of Blood implement, as `quick_cache::Weighter<K, V>`.

use std::collections::BTreeMap;
pub use std::ops::{Deref, DerefMut};

/// What an entry of a cache weighs.
#[cfg_attr(blood, blood::visible)]
pub trait Weighs<K, V> {
    fn weight(&self, key: &K, value: &V) -> u64;
    /// What is left of a value that is too heavy.
    fn cut(&mut self, key: &K, value: V, most: u64) -> Option<V>;
    /// Which of both is given up first.
    fn first<'a>(&'a self, one: &'a V, _other: &V) -> &'a V {
        one
    }
    fn name(&self) -> String {
        "a weigher".into()
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn heaviest<K, V, W: Weighs<K, V>>(weigher: &W, all: Vec<(K, V)>) -> Option<K> {
    all.into_iter().max_by_key(|(key, value)| weigher.weight(key, value)).map(|(key, _)| key)
}

/// The same with the parameters in another order, and the one that has the trait first.
#[cfg_attr(blood, blood::visible)]
pub fn weight_of<W: Weighs<K, V>, V, K: Clone>(weigher: W, value: V, key: K) -> u64 {
    weigher.weight(&key.clone(), &value)
}

/// A store that holds values up to a weight.
pub struct Scale<K, V, W> {
    weigher: W,
    most: u64,
    values: BTreeMap<K, V>,
}

#[cfg_attr(blood, blood::expose)]
pub type ScaleOf<K: Ord, V, W: Weighs<K, V>> = Scale<K, V, W>;

impl<K: Ord, V, W: Weighs<K, V>> Scale<K, V, W> {
    pub fn with_weigher(most: u64, weigher: W) -> Self {
        Scale { weigher, most, values: BTreeMap::new() }
    }
    pub fn put(&mut self, key: K, value: V) -> bool {
        let value = match self.weigher.weight(&key, &value) > self.most {
            true => self.weigher.cut(&key, value, self.most),
            false => Some(value),
        };
        let Some(value) = value else { return false };
        self.values.insert(key, value);
        true
    }
    pub fn get(&self, key: &K) -> Option<&V> {
        self.values.get(key)
    }
    pub fn total(&self) -> u64 {
        self.values.iter().map(|(key, value)| self.weigher.weight(key, value)).sum()
    }
    /// On another thread.
    pub fn total_elsewhere(&self) -> u64
    where
        K: Sync,
        V: Sync,
        W: Sync,
    {
        std::thread::scope(|scope| scope.spawn(|| self.total()).join().unwrap())
    }
}

/// An entry that is weighed again when it is given back: each `impl` of it asks for the trait, as the type does.
pub struct Held<'a, K: Ord, V, W: Weighs<K, V>> {
    scale: &'a mut Scale<K, V, W>,
    key: K,
}

#[cfg_attr(blood, blood::expose(traits = [Deref, DerefMut]))]
pub type HeldOf<'a, K: Ord, V, W: Weighs<K, V>> = Held<'a, K, V, W>;

impl<K: Ord, V, W: Weighs<K, V>> Deref for Held<'_, K, V, W> {
    type Target = V;
    fn deref(&self) -> &V {
        &self.scale.values[&self.key]
    }
}

impl<K: Ord, V, W: Weighs<K, V>> DerefMut for Held<'_, K, V, W> {
    fn deref_mut(&mut self) -> &mut V {
        self.scale.values.get_mut(&self.key).expect("it is there")
    }
}

impl<K: Ord, V, W: Weighs<K, V>> Scale<K, V, W> {
    pub fn hold(&mut self, key: K) -> Option<Held<'_, K, V, W>> {
        self.values.contains_key(&key).then_some(Held { scale: self, key })
    }
}

/// A trait for values of one type with each other.
#[cfg_attr(blood, blood::visible)]
pub trait Joins<T = Self>: Sized {
    fn join(self, other: T) -> Self;
    fn part(&self, of: &T) -> Result<T, String>;
}

#[cfg_attr(blood, blood::visible)]
pub fn join_all<T: Joins>(all: Vec<T>) -> Option<T> {
    all.into_iter().reduce(T::join)
}

#[cfg_attr(blood, blood::visible)]
pub fn join_parts<T: Joins<U>, U>(whole: T, parts: Vec<U>) -> Result<T, String> {
    parts.into_iter().try_fold(whole, |whole, part| {
        let part = whole.part(&part)?;
        Ok(whole.join(part))
    })
}

/// One that gives what its parameter is, and takes only what is copied.
#[cfg_attr(blood, blood::visible)]
pub trait Strides<P: Copy> {
    fn beside(&self, place: P, by: i32) -> P;
}

#[cfg_attr(blood, blood::visible)]
pub fn walk_strides<P: Copy + PartialEq, S: Strides<P>>(steps: &[S], from: P) -> Vec<P> {
    let mut at = from;
    let mut all = vec![from];
    for step in steps {
        at = step.beside(at, 1);
        if at != from {
            all.push(at);
        }
    }
    all
}
