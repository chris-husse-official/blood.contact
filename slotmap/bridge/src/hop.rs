//! `HopSlotMap`, its iterators, and what has no such name.
#![allow(deprecated)]

use crate::keys::SavedKey;
use crate::{DefaultKey, JsonError};
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
use upstream::hop;

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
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

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn hop_at<V>(map: &HopSlotMap<V>, key: DefaultKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn hop_at_mut<V>(map: &mut HopSlotMap<V>, key: DefaultKey) -> &mut V {
    &mut map[key]
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn hop_get_disjoint_mut_2<V>(
    map: &mut HopSlotMap<V>,
    a: DefaultKey,
    b: DefaultKey,
) -> Option<(&mut V, &mut V)> {
    map.get_disjoint_mut([a, b]).map(|[a, b]| (a, b))
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn hop_get_disjoint_mut_3<V>(
    map: &mut HopSlotMap<V>,
    a: DefaultKey,
    b: DefaultKey,
    c: DefaultKey,
) -> Option<(&mut V, &mut V, &mut V)> {
    map.get_disjoint_mut([a, b, c]).map(|[a, b, c]| (a, b, c))
}

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(methods = [with_key, insert, remove, get, contains_key, insert_with_key, drain, iter, len, values]))]
pub type SavedHopSlotMap<V: Serialize + DeserializeOwned> = upstream::HopSlotMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedHopSlotMapValues<'a, V: Serialize + DeserializeOwned> = hop::Values<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedHopSlotMapDrain<'a, V: Serialize + DeserializeOwned> = hop::Drain<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedHopSlotMapIter<'a, V: Serialize + DeserializeOwned> = hop::Iter<'a, SavedKey, V>;

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn hop_to_json<V: Serialize + DeserializeOwned>(map: &SavedHopSlotMap<V>) -> Result<String, JsonError> {
    serde_json::to_string(map)
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn hop_from_json<V: Serialize + DeserializeOwned>(text: &str) -> Result<SavedHopSlotMap<V>, JsonError> {
    serde_json::from_str(text)
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn saved_hop_at_mut<V: Serialize + DeserializeOwned>(
    map: &mut SavedHopSlotMap<V>,
    key: SavedKey,
) -> &mut V {
    &mut map[key]
}
