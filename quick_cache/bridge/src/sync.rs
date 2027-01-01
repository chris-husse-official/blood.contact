//! `quick_cache::sync`.

use crate::{ClosureWeighter, DefaultHashBuilder, UnitWeighter};
use std::hash::Hash;
#[cfg(not(target_family = "wasm"))]
use std::sync::LazyLock;
use std::time::Duration;
#[cfg(not(target_family = "wasm"))]
use tokio::runtime::Runtime;
use upstream::sync::{self, EntryAction, EntryResult, GuardResult};

#[cfg_attr(blood, blood::expose)]
pub use upstream::sync::LockContention;

#[cfg_attr(blood, blood::expose)]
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

/// Which `EntryAction` it is.
///
/// By hand: generic-data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub enum Action {
    /// What is beside it says with what.
    Retain,
    Remove,
    ReplaceWithGuard,
}

/// An `EntryAction`. `Retain` without a value would have no answer.
fn action<T>((action, given): (Action, Option<T>)) -> EntryAction<T> {
    match action {
        Action::Retain => EntryAction::Retain(given.expect("`Retain` comes with a value")),
        Action::Remove => EntryAction::Remove,
        Action::ReplaceWithGuard => EntryAction::ReplaceWithGuard,
    }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn entry<'a, K: Hash + Eq + Clone, V: Clone, T>(
    cache: &'a SyncCache<K, V>,
    key: &K,
    timeout: Option<Duration>,
    on_occupied: impl FnOnce(&K, &mut V) -> (Action, Option<T>),
) -> SyncEntryResult<'a, K, V, T> {
    cache.entry(key, timeout, |key, value| action(on_occupied(key, value)))
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub async fn entry_async<'a, K: Hash + Eq + Clone + Send + Sync, V: Clone + Send + Sync, T>(
    cache: &'a SyncCache<K, V>,
    key: &K,
    on_occupied: impl FnOnce(&K, &mut V) -> (Action, Option<T>),
) -> SyncEntryResult<'a, K, V, T> {
    cache.entry_async(key, |key, value| action(on_occupied(key, value))).await
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn retained<'r, K: Hash + Eq + Clone, V: Clone, T>(result: &'r SyncEntryResult<'_, K, V, T>) -> Option<&'r T> {
    if let EntryResult::Retained(given) = result { Some(given) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn removed<'r, K: Hash + Eq + Clone, V: Clone, T>(result: &'r SyncEntryResult<'_, K, V, T>) -> Option<(&'r K, &'r V)> {
    if let EntryResult::Removed(key, value) = result { Some((key, value)) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn replaced<'a, K: Hash + Eq + Clone, V: Clone, T>(result: SyncEntryResult<'a, K, V, T>) -> Option<(SyncGuard<'a, K, V>, V)> {
    if let EntryResult::Replaced(guard, old) = result { Some((guard, old)) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn vacant<'a, K: Hash + Eq + Clone, V: Clone, T>(result: SyncEntryResult<'a, K, V, T>) -> Option<SyncGuard<'a, K, V>> {
    if let EntryResult::Vacant(guard) = result { Some(guard) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn timed_out<K: Hash + Eq + Clone, V: Clone, T>(result: &SyncEntryResult<'_, K, V, T>) -> bool {
    matches!(result, EntryResult::Timeout)
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn value<K: Hash + Eq + Clone, V: Clone>(result: &SyncGuardResult<'_, K, V>) -> Option<V> {
    if let GuardResult::Value(value) = result { Some(value.clone()) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn guard<'a, K: Hash + Eq + Clone, V: Clone>(
    result: SyncGuardResult<'a, K, V>,
) -> Option<SyncGuard<'a, K, V>> {
    if let GuardResult::Guard(guard) = result { Some(guard) } else { None }
}

/// As a `GuardResult`, which the crate gives where nothing is `async`.
///
/// By hand: object-in-error.
#[cfg_attr(blood, blood::visible)]
pub async fn get_value_or_guard_async<'a, K: Hash + Eq + Clone + Send + Sync, V: Clone + Send + Sync>(
    cache: &'a SyncCache<K, V>,
    key: &K,
) -> SyncGuardResult<'a, K, V> {
    match cache.get_value_or_guard_async(key).await {
        Ok(value) => GuardResult::Value(value),
        Err(guard) => GuardResult::Guard(guard),
    }
}

/// The same, dropped where it waits after `limit`, which is a `GuardResult::Timeout`.
///
/// By hand: borrowed-operations.
#[cfg(not(target_family = "wasm"))]
#[cfg_attr(blood, blood::visible)]
pub async fn get_value_or_guard_async_within<
    'a,
    K: Hash + Eq + Clone + Send + Sync,
    V: Clone + Send + Sync,
>(
    cache: &'a SyncCache<K, V>,
    key: &K,
    limit: Duration,
) -> SyncGuardResult<'a, K, V> {
    static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("a runtime"));
    let waiting = {
        let _clock = RUNTIME.enter();
        tokio::time::timeout(limit, cache.get_value_or_guard_async(key))
    };
    match waiting.await {
        Ok(Ok(value)) => GuardResult::Value(value),
        Ok(Err(guard)) => GuardResult::Guard(guard),
        Err(_) => GuardResult::Timeout,
    }
}

/// By hand: future-parameters.
#[cfg_attr(blood, blood::visible)]
pub async fn get_or_insert_async<K: Hash + Eq + Clone + Send + Sync, V: Clone + Send + Sync, E>(
    cache: &SyncCache<K, V>,
    key: &K,
    with: impl FnOnce() -> Result<V, E>,
) -> Result<V, E> {
    cache.get_or_insert_async(key, async { with() }).await
}

/// What was not inserted.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn try_insert<K: Hash + Eq + Clone, V: Clone>(
    cache: &SyncCache<K, V>,
    key: K,
    value: V,
) -> Option<(K, V)> {
    cache.try_insert(key, value).err()
}

#[cfg_attr(blood, blood::expose)]
pub type SyncWeightedCache<K: Hash + Eq + Clone, V: Clone> = sync::Cache<K, V, ClosureWeighter<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type SyncWeightedGuard<'a, K: Hash + Eq + Clone, V: Clone> = sync::PlaceholderGuard<
    'a,
    K,
    V,
    ClosureWeighter<K, V>,
    DefaultHashBuilder,
    sync::DefaultLifecycle<K, V>,
>;
#[cfg_attr(blood, blood::expose)]
pub type SyncWeightedEntryResult<'a, K: Hash + Eq + Clone, V: Clone, T> = sync::EntryResult<
    'a,
    K,
    V,
    ClosureWeighter<K, V>,
    DefaultHashBuilder,
    sync::DefaultLifecycle<K, V>,
    T,
>;

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn weighted_entry<'a, K: Hash + Eq + Clone, V: Clone, T>(
    cache: &'a SyncWeightedCache<K, V>,
    key: &K,
    timeout: Option<Duration>,
    on_occupied: impl FnOnce(&K, &mut V) -> (Action, Option<T>),
) -> SyncWeightedEntryResult<'a, K, V, T> {
    cache.entry(key, timeout, |key, value| action(on_occupied(key, value)))
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn weighted_retained<'r, K: Hash + Eq + Clone, V: Clone, T>(result: &'r SyncWeightedEntryResult<'_, K, V, T>) -> Option<&'r T> {
    if let EntryResult::Retained(given) = result { Some(given) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn weighted_removed<'r, K: Hash + Eq + Clone, V: Clone, T>(result: &'r SyncWeightedEntryResult<'_, K, V, T>) -> Option<(&'r K, &'r V)> {
    if let EntryResult::Removed(key, value) = result { Some((key, value)) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn weighted_replaced<'a, K: Hash + Eq + Clone, V: Clone, T>(result: SyncWeightedEntryResult<'a, K, V, T>) -> Option<(SyncWeightedGuard<'a, K, V>, V)> {
    if let EntryResult::Replaced(guard, old) = result { Some((guard, old)) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn weighted_vacant<'a, K: Hash + Eq + Clone, V: Clone, T>(result: SyncWeightedEntryResult<'a, K, V, T>) -> Option<SyncWeightedGuard<'a, K, V>> {
    if let EntryResult::Vacant(guard) = result { Some(guard) } else { None }
}
