//! `quick_cache::sync`.

use crate::{DefaultHashBuilder, UnitWeighter, Weighter};
use std::hash::Hash;
use upstream::sync;

#[cfg_attr(blood, blood::expose)]
pub use upstream::sync::LockContention;

#[cfg_attr(blood, blood::expose(with = [get(Q = _), get(Q = like), entry(Q = _, T = _), entry_async(Q = _, T = _)]))]
pub type SyncCache<K: Hash + Eq + Clone, V: Clone> = sync::Cache<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type SyncLifecycle<K: Hash + Eq + Clone, V: Clone> = sync::DefaultLifecycle<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type SyncIter<'a, K: Hash + Eq + Clone, V: Clone> =
    sync::Iter<'a, K, V, UnitWeighter, DefaultHashBuilder, sync::DefaultLifecycle<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type SyncDrain<'a, K: Hash + Eq + Clone, V: Clone> =
    sync::Drain<'a, K, V, UnitWeighter, DefaultHashBuilder, sync::DefaultLifecycle<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type SyncGuard<'a, K: Hash + Eq + Clone, V: Clone> =
    sync::PlaceholderGuard<'a, K, V, UnitWeighter, DefaultHashBuilder, sync::DefaultLifecycle<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type SyncGuardResult<'a, K: Hash + Eq + Clone, V: Clone> =
    sync::GuardResult<'a, K, V, UnitWeighter, DefaultHashBuilder, sync::DefaultLifecycle<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type SyncEntryResult<'a, K: Hash + Eq + Clone, V: Clone, T> =
    sync::EntryResult<'a, K, V, UnitWeighter, DefaultHashBuilder, sync::DefaultLifecycle<K, V>, T>;

/// What the closure of `entry` says.
#[cfg_attr(blood, blood::expose)]
pub type EntryAction<T> = sync::EntryAction<T>;

#[cfg_attr(blood, blood::expose(with = [entry(Q = _, T = _)]))]
pub type SyncWeightedCache<K: Hash + Eq + Clone, V: Clone, W: Weighter<K, V> + Clone> = sync::Cache<K, V, W>;
#[cfg_attr(blood, blood::expose)]
pub type SyncWeightedGuard<'a, K: Hash + Eq + Clone, V: Clone, W: Weighter<K, V> + Clone> = sync::PlaceholderGuard<
    'a,
    K,
    V,
    W,
    DefaultHashBuilder,
    sync::DefaultLifecycle<K, V>,
>;
#[cfg_attr(blood, blood::expose)]
pub type SyncWeightedEntryResult<'a, K: Hash + Eq + Clone, V: Clone, W: Weighter<K, V> + Clone, T> = sync::EntryResult<
    'a,
    K,
    V,
    W,
    DefaultHashBuilder,
    sync::DefaultLifecycle<K, V>,
    T,
>;
