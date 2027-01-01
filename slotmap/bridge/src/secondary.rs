//! `SecondaryMap`, its iterators and entries, and what has no such name.

use crate::keys::SavedKey;
use crate::{DefaultKey, JsonError};
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
use upstream::secondary;

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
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

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_at<V: PartialEq>(map: &SecondaryMap<V>, key: DefaultKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_at_mut<V: PartialEq>(map: &mut SecondaryMap<V>, key: DefaultKey) -> &mut V {
    &mut map[key]
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_get_disjoint_mut_2<V: PartialEq>(
    map: &mut SecondaryMap<V>,
    a: DefaultKey,
    b: DefaultKey,
) -> Option<(&mut V, &mut V)> {
    map.get_disjoint_mut([a, b]).map(|[a, b]| (a, b))
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_get_disjoint_mut_3<V: PartialEq>(
    map: &mut SecondaryMap<V>,
    a: DefaultKey,
    b: DefaultKey,
    c: DefaultKey,
) -> Option<(&mut V, &mut V, &mut V)> {
    map.get_disjoint_mut([a, b, c]).map(|[a, b, c]| (a, b, c))
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_occupied<V: PartialEq>(
    entry: SecondaryMapEntry<'_, V>,
) -> Option<SecondaryMapOccupiedEntry<'_, V>> {
    if let secondary::Entry::Occupied(entry) = entry { Some(entry) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_vacant<V: PartialEq>(
    entry: SecondaryMapEntry<'_, V>,
) -> Option<SecondaryMapVacantEntry<'_, V>> {
    if let secondary::Entry::Vacant(entry) = entry { Some(entry) } else { None }
}

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(methods = [new, insert, remove, get, contains_key, duplicate, values]))]
pub type SavedSecondaryMap<V: Serialize + DeserializeOwned> = upstream::SecondaryMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSecondaryMapValues<'a, V: Serialize + DeserializeOwned> = secondary::Values<'a, SavedKey, V>;

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_to_json<V: Serialize + DeserializeOwned>(
    map: &SavedSecondaryMap<V>,
) -> Result<String, JsonError> {
    serde_json::to_string(map)
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn secondary_from_json<V: Serialize + DeserializeOwned>(
    text: &str,
) -> Result<SavedSecondaryMap<V>, JsonError> {
    serde_json::from_str(text)
}
