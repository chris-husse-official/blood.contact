//! `lru` for Blood: a name for each of its types. No function had to be written by hand.

use std::hash::Hash;
pub use std::iter::{DoubleEndedIterator, ExactSizeIterator, IntoIterator};

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type LruCache<K: Hash + Eq, V> = upstream::LruCache<K, V>;
#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
pub type Iter<'a, K: Hash + Eq, V> = upstream::Iter<'a, K, V>;
#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
pub type IterMut<'a, K: Hash + Eq, V> = upstream::IterMut<'a, K, V>;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub type IntoIter<K: Hash + Eq, V> = upstream::IntoIter<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type DefaultHasher = upstream::DefaultHasher;

/// How many entries a cache has room for.
#[cfg_attr(blood, blood::expose)]
pub type NonZeroUsize = std::num::NonZero<usize>;
