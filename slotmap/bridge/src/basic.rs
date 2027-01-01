//! `SlotMap`, its iterators, and what has no such name.

use crate::keys::SavedKey;
use crate::{DefaultKey, JsonError};
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
use upstream::basic;

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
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

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn slotmap_at<V>(map: &SlotMap<V>, key: DefaultKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn slotmap_at_mut<V>(map: &mut SlotMap<V>, key: DefaultKey) -> &mut V {
    &mut map[key]
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn slotmap_get_disjoint_mut_2<V>(
    map: &mut SlotMap<V>,
    a: DefaultKey,
    b: DefaultKey,
) -> Option<(&mut V, &mut V)> {
    map.get_disjoint_mut([a, b]).map(|[a, b]| (a, b))
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn slotmap_get_disjoint_mut_3<V>(
    map: &mut SlotMap<V>,
    a: DefaultKey,
    b: DefaultKey,
    c: DefaultKey,
) -> Option<(&mut V, &mut V, &mut V)> {
    map.get_disjoint_mut([a, b, c]).map(|[a, b, c]| (a, b, c))
}

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(methods = [with_key, insert, remove, get, contains_key, insert_with_key, drain, iter, len, values]))]
pub type SavedSlotMap<V: Serialize + DeserializeOwned> = upstream::SlotMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSlotMapValues<'a, V: Serialize + DeserializeOwned> = basic::Values<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSlotMapDrain<'a, V: Serialize + DeserializeOwned> = basic::Drain<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSlotMapIter<'a, V: Serialize + DeserializeOwned> = basic::Iter<'a, SavedKey, V>;

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn slotmap_to_json<V: Serialize + DeserializeOwned>(map: &SavedSlotMap<V>) -> Result<String, JsonError> {
    serde_json::to_string(map)
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn slotmap_from_json<V: Serialize + DeserializeOwned>(text: &str) -> Result<SavedSlotMap<V>, JsonError> {
    serde_json::from_str(text)
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn saved_slotmap_at_mut<V: Serialize + DeserializeOwned>(
    map: &mut SavedSlotMap<V>,
    key: SavedKey,
) -> &mut V {
    &mut map[key]
}
