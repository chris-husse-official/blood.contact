//! `SlotMap`, its iterators, and what has no such name.

use crate::keys::SavedKey;
use crate::DefaultKey;
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
pub use std::ops::{Index, IndexMut};
use upstream::basic;

#[cfg_attr(blood, blood::expose(
    methods = [.., get_unchecked, get_unchecked_mut],
    traits = [Index, IndexMut, IntoIterator],
    with = [get_disjoint_mut(N = 2), get_disjoint_mut(N = 3), get_disjoint_unchecked_mut(N = 2)],
))]
pub type SlotMap<V> = upstream::SlotMap<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapIter<'a, V> = basic::Iter<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapIterMut<'a, V> = basic::IterMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapKeys<'a, V> = basic::Keys<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapValues<'a, V> = basic::Values<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapValuesMut<'a, V> = basic::ValuesMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapDrain<'a, V> = basic::Drain<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotMapIntoIter<V> = basic::IntoIter<DefaultKey, V>;

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(traits = [IndexMut], methods = [with_key, insert, remove, get, contains_key, insert_with_key, drain, iter, len, values, index_mut]))]
pub type SavedSlotMap<V: Serialize + DeserializeOwned> = upstream::SlotMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSlotMapValues<'a, V: Serialize + DeserializeOwned> = basic::Values<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSlotMapDrain<'a, V: Serialize + DeserializeOwned> = basic::Drain<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSlotMapIter<'a, V: Serialize + DeserializeOwned> = basic::Iter<'a, SavedKey, V>;
