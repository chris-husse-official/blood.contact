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
