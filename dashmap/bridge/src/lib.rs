//! `dashmap` for Blood: a name for each of its types.

use std::hash::Hash;
pub use std::iter::IntoIterator;

#[cfg_attr(blood, blood::expose)]
pub use std::hash::RandomState;

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type DashMap<K: Hash + Eq, V> = upstream::DashMap<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type ReadOnlyView<K: Hash + Eq, V> = upstream::ReadOnlyView<K, V>;
#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type DashSet<K: Hash + Eq> = upstream::DashSet<K>;

#[cfg_attr(blood, blood::expose)]
pub type OwningIter<K: Hash + Eq, V> = upstream::iter::OwningIter<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type Iter<'a, K: Hash + Eq, V> = upstream::iter::Iter<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type IterMut<'a, K: Hash + Eq, V> = upstream::iter::IterMut<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type SetOwningIter<K: Hash + Eq> = upstream::iter_set::OwningIter<K, RandomState>;
#[cfg_attr(blood, blood::expose)]
pub type SetIter<'a, K: Hash + Eq> = upstream::iter_set::Iter<'a, K, RandomState, upstream::DashMap<K, ()>>;

#[cfg_attr(blood, blood::expose)]
pub type Ref<'a, K: Hash + Eq, V> = upstream::mapref::one::Ref<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type RefMut<'a, K: Hash + Eq, V> = upstream::mapref::one::RefMut<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type RefMulti<'a, K: Hash + Eq, V> = upstream::mapref::multiple::RefMulti<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type RefMutMulti<'a, K: Hash + Eq, V> = upstream::mapref::multiple::RefMutMulti<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type SetRef<'a, K: Hash + Eq> = upstream::setref::one::Ref<'a, K>;
#[cfg_attr(blood, blood::expose)]
pub type SetRefMulti<'a, K: Hash + Eq> = upstream::setref::multiple::RefMulti<'a, K>;

#[cfg_attr(blood, blood::expose)]
pub type Entry<'a, K: Hash + Eq, V> = upstream::Entry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type OccupiedEntry<'a, K: Hash + Eq, V> = upstream::OccupiedEntry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type VacantEntry<'a, K: Hash + Eq, V> = upstream::VacantEntry<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type TryResult<'a, K: Hash + Eq, V> = upstream::try_result::TryResult<Ref<'a, K, V>>;
#[cfg_attr(blood, blood::expose)]
pub type TryResultMut<'a, K: Hash + Eq, V> = upstream::try_result::TryResult<RefMut<'a, K, V>>;
/// Without a mark: an error crosses as its text.
pub use upstream::TryReserveError;

/// An iterator without a name, which the methods of `ReadOnlyView` give.
pub struct Opaque<'a, T>(Box<dyn Iterator<Item = T> + 'a>);

impl<T> Iterator for Opaque<'_, T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.0.next()
    }
}

#[cfg_attr(blood, blood::expose)]
pub type ViewIter<'a, K: Hash + Eq, V> = Opaque<'a, (&'a K, &'a V)>;
#[cfg_attr(blood, blood::expose)]
pub type Parts<'a, T> = Opaque<'a, &'a T>;

/// By hand: opaque-results.
#[cfg_attr(blood, blood::visible)]
pub fn view_iter<K: Hash + Eq, V>(view: &ReadOnlyView<K, V>) -> ViewIter<'_, K, V> {
    Opaque(Box::new(view.iter()))
}

/// By hand: opaque-results.
#[cfg_attr(blood, blood::visible)]
pub fn view_keys<K: Hash + Eq, V>(view: &ReadOnlyView<K, V>) -> Parts<'_, K> {
    Opaque(Box::new(view.keys()))
}

/// By hand: opaque-results.
#[cfg_attr(blood, blood::visible)]
pub fn view_values<K: Hash + Eq, V>(view: &ReadOnlyView<K, V>) -> Parts<'_, V> {
    Opaque(Box::new(view.values()))
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn is_vacant<K: Hash + Eq, V>(entry: &Entry<'_, K, V>) -> bool {
    matches!(entry, upstream::Entry::Vacant(_))
}

/// What an occupied entry holds.
///
/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn occupied_get<'e, K: Hash + Eq, V>(entry: &'e Entry<'_, K, V>) -> Option<&'e V> {
    if let upstream::Entry::Occupied(entry) = entry { Some(entry.get()) } else { None }
}
