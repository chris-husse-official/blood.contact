//! `quick_cache::unsync`.

use crate::{DefaultHashBuilder, UnitWeighter, Weighter};
use std::hash::Hash;
pub use std::ops::{Deref, DerefMut};
use upstream::unsync;

#[cfg_attr(blood, blood::expose(with = [get(Q = _), get(Q = like)]))]
pub type UnsyncCache<K: Hash + Eq, V> = unsync::Cache<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncLifecycle<K: Hash + Eq, V> = unsync::DefaultLifecycle<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncGuard<'a, K: Hash + Eq, V> =
    unsync::Guard<'a, K, V, UnitWeighter, DefaultHashBuilder, unsync::DefaultLifecycle<K, V>>;
#[cfg_attr(blood, blood::expose(traits = [Deref, DerefMut]))]
pub type UnsyncRefMut<'a, K: Hash + Eq, V> =
    unsync::RefMut<'a, K, V, UnitWeighter, DefaultHashBuilder, unsync::DefaultLifecycle<K, V>>;

#[cfg_attr(blood, blood::expose)]
pub type UnsyncWeightedCache<K: Hash + Eq, V, W: Weighter<K, V>> = unsync::Cache<K, V, W>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncWeightedGuard<'a, K: Hash + Eq, V, W: Weighter<K, V>> = unsync::Guard<
    'a,
    K,
    V,
    W,
    DefaultHashBuilder,
    unsync::DefaultLifecycle<K, V>,
>;
#[cfg_attr(blood, blood::expose(traits = [Deref, DerefMut]))]
pub type UnsyncWeightedRefMut<'a, K: Hash + Eq, V, W: Weighter<K, V>> = unsync::RefMut<
    'a,
    K,
    V,
    W,
    DefaultHashBuilder,
    unsync::DefaultLifecycle<K, V>,
>;
