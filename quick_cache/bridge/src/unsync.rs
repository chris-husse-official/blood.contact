//! `quick_cache::unsync`.

use crate::{ClosureWeighter, DefaultHashBuilder, UnitWeighter};
use std::hash::Hash;
use upstream::unsync;

#[cfg_attr(blood, blood::expose)]
pub type UnsyncCache<K: Hash + Eq, V> = unsync::Cache<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncLifecycle<K: Hash + Eq, V> = unsync::DefaultLifecycle<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncGuard<'a, K: Hash + Eq, V> =
    unsync::Guard<'a, K, V, UnitWeighter, DefaultHashBuilder, unsync::DefaultLifecycle<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncRefMut<'a, K: Hash + Eq, V> =
    unsync::RefMut<'a, K, V, UnitWeighter, DefaultHashBuilder, unsync::DefaultLifecycle<K, V>>;

#[cfg_attr(blood, blood::expose)]
pub type UnsyncWeightedCache<K: Hash + Eq, V> = unsync::Cache<K, V, ClosureWeighter<K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncWeightedGuard<'a, K: Hash + Eq, V> = unsync::Guard<
    'a,
    K,
    V,
    ClosureWeighter<K, V>,
    DefaultHashBuilder,
    unsync::DefaultLifecycle<K, V>,
>;
#[cfg_attr(blood, blood::expose)]
pub type UnsyncWeightedRefMut<'a, K: Hash + Eq, V> = unsync::RefMut<
    'a,
    K,
    V,
    ClosureWeighter<K, V>,
    DefaultHashBuilder,
    unsync::DefaultLifecycle<K, V>,
>;

/// What is there, or the guard to insert it.
///
/// By hand: object-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn get_ref_or_guard<'a, K: Hash + Eq + Clone, V>(
    cache: &'a mut UnsyncCache<K, V>,
    key: &K,
) -> (Option<&'a V>, Option<UnsyncGuard<'a, K, V>>) {
    match cache.get_ref_or_guard(key) {
        Ok(value) => (Some(value), None),
        Err(guard) => (None, Some(guard)),
    }
}

/// By hand: object-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn get_mut_or_guard<'a, K: Hash + Eq + Clone, V>(
    cache: &'a mut UnsyncCache<K, V>,
    key: &K,
) -> (Option<UnsyncRefMut<'a, K, V>>, Option<UnsyncGuard<'a, K, V>>) {
    match cache.get_mut_or_guard(key) {
        Ok(value) => (value, None),
        Err(guard) => (None, Some(guard)),
    }
}

/// By hand: deref-methods.
#[cfg_attr(blood, blood::visible)]
pub fn deref_mut<'r, K: Hash + Eq, V>(value: &'r mut UnsyncRefMut<'_, K, V>) -> &'r mut V {
    value
}

/// By hand: deref-methods.
#[cfg_attr(blood, blood::visible)]
pub fn weighted_deref_mut<'r, K: Hash + Eq, V>(value: &'r mut UnsyncWeightedRefMut<'_, K, V>) -> &'r mut V {
    value
}
