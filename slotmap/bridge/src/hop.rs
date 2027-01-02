//! `HopSlotMap`, its iterators, and what has no such name.
#![allow(deprecated)]

use crate::keys::SavedKey;
use crate::DefaultKey;
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
pub use std::ops::{Index, IndexMut};
use upstream::hop;

#[cfg_attr(blood, blood::expose(
    methods = [.., get_unchecked, get_unchecked_mut],
    traits = [Index, IndexMut, IntoIterator],
    with = [get_disjoint_mut(N = 2), get_disjoint_mut(N = 3), get_disjoint_unchecked_mut(N = 2)],
))]
pub type HopSlotMap<V> = upstream::HopSlotMap<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapIter<'a, V> = hop::Iter<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapIterMut<'a, V> = hop::IterMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapKeys<'a, V> = hop::Keys<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapValues<'a, V> = hop::Values<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapValuesMut<'a, V> = hop::ValuesMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapDrain<'a, V> = hop::Drain<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type HopSlotMapIntoIter<V> = hop::IntoIter<DefaultKey, V>;

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(traits = [IndexMut], methods = [with_key, insert, remove, get, contains_key, insert_with_key, drain, iter, len, values, index_mut]))]
pub type SavedHopSlotMap<V: Serialize + DeserializeOwned> = upstream::HopSlotMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedHopSlotMapValues<'a, V: Serialize + DeserializeOwned> = hop::Values<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedHopSlotMapDrain<'a, V: Serialize + DeserializeOwned> = hop::Drain<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedHopSlotMapIter<'a, V: Serialize + DeserializeOwned> = hop::Iter<'a, SavedKey, V>;
