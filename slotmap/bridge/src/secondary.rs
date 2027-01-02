//! `SecondaryMap`, its iterators and entries, and what has no such name.

use crate::keys::SavedKey;
use crate::DefaultKey;
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
pub use std::ops::{Index, IndexMut};
use upstream::secondary;

#[cfg_attr(blood, blood::expose(
    methods = [.., get_unchecked, get_unchecked_mut],
    traits = [Index, IndexMut, IntoIterator],
    with = [get_disjoint_mut(N = 2), get_disjoint_mut(N = 3), get_disjoint_unchecked_mut(N = 2)],
))]
pub type SecondaryMap<V: PartialEq> = upstream::SecondaryMap<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapIter<'a, V: PartialEq> = secondary::Iter<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapIterMut<'a, V: PartialEq> = secondary::IterMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapKeys<'a, V: PartialEq> = secondary::Keys<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapValues<'a, V: PartialEq> = secondary::Values<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapValuesMut<'a, V: PartialEq> = secondary::ValuesMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapDrain<'a, V: PartialEq> = secondary::Drain<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapIntoIter<V: PartialEq> = secondary::IntoIter<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapEntry<'a, V: PartialEq> = secondary::Entry<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapOccupiedEntry<'a, V: PartialEq> = secondary::OccupiedEntry<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SecondaryMapVacantEntry<'a, V: PartialEq> = secondary::VacantEntry<'a, DefaultKey, V>;

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(methods = [new, insert, remove, get, contains_key, duplicate, values]))]
pub type SavedSecondaryMap<V: Serialize + DeserializeOwned> = upstream::SecondaryMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSecondaryMapValues<'a, V: Serialize + DeserializeOwned> = secondary::Values<'a, SavedKey, V>;
