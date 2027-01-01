//! `SparseSecondaryMap`, its iterators and entries, and what has no such name.

use crate::keys::SavedKey;
use crate::{DefaultKey, JsonError};
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
use upstream::sparse_secondary;

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type SparseSecondaryMap<V: PartialEq> = upstream::SparseSecondaryMap<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapIter<'a, V: PartialEq> = sparse_secondary::Iter<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapIterMut<'a, V: PartialEq> = sparse_secondary::IterMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapKeys<'a, V: PartialEq> = sparse_secondary::Keys<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapValues<'a, V: PartialEq> = sparse_secondary::Values<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapValuesMut<'a, V: PartialEq> = sparse_secondary::ValuesMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapDrain<'a, V: PartialEq> = sparse_secondary::Drain<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapIntoIter<V: PartialEq> = sparse_secondary::IntoIter<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapEntry<'a, V: PartialEq> = sparse_secondary::Entry<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapOccupiedEntry<'a, V: PartialEq> =
    sparse_secondary::OccupiedEntry<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SparseSecondaryMapVacantEntry<'a, V: PartialEq> = sparse_secondary::VacantEntry<'a, DefaultKey, V>;

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_at<V: PartialEq>(map: &SparseSecondaryMap<V>, key: DefaultKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_at_mut<V: PartialEq>(map: &mut SparseSecondaryMap<V>, key: DefaultKey) -> &mut V {
    &mut map[key]
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_get_disjoint_mut_2<V: PartialEq>(
    map: &mut SparseSecondaryMap<V>,
    a: DefaultKey,
    b: DefaultKey,
) -> Option<(&mut V, &mut V)> {
    map.get_disjoint_mut([a, b]).map(|[a, b]| (a, b))
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_get_disjoint_mut_3<V: PartialEq>(
    map: &mut SparseSecondaryMap<V>,
    a: DefaultKey,
    b: DefaultKey,
    c: DefaultKey,
) -> Option<(&mut V, &mut V, &mut V)> {
    map.get_disjoint_mut([a, b, c]).map(|[a, b, c]| (a, b, c))
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_occupied<V: PartialEq>(
    entry: SparseSecondaryMapEntry<'_, V>,
) -> Option<SparseSecondaryMapOccupiedEntry<'_, V>> {
    if let sparse_secondary::Entry::Occupied(entry) = entry { Some(entry) } else { None }
}

/// By hand: enum-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_vacant<V: PartialEq>(
    entry: SparseSecondaryMapEntry<'_, V>,
) -> Option<SparseSecondaryMapVacantEntry<'_, V>> {
    if let sparse_secondary::Entry::Vacant(entry) = entry { Some(entry) } else { None }
}

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(methods = [new, insert, remove, get, contains_key, duplicate, values]))]
pub type SavedSparseSecondaryMap<V: Serialize + DeserializeOwned> = upstream::SparseSecondaryMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedSparseSecondaryMapValues<'a, V: Serialize + DeserializeOwned> =
    sparse_secondary::Values<'a, SavedKey, V>;

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_to_json<V: Serialize + DeserializeOwned>(
    map: &SavedSparseSecondaryMap<V>,
) -> Result<String, JsonError> {
    serde_json::to_string(map)
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn sparse_from_json<V: Serialize + DeserializeOwned>(
    text: &str,
) -> Result<SavedSparseSecondaryMap<V>, JsonError> {
    serde_json::from_str(text)
}

/// The same with another hasher, and with values that can be compared.
#[cfg_attr(blood, blood::expose(methods = [default, insert, len, iter, eq]))]
pub type FastSparseSecondaryMap<V: PartialEq> =
    upstream::SparseSecondaryMap<DefaultKey, V, fxhash::FxBuildHasher>;
/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn fast_at<V: PartialEq>(map: &FastSparseSecondaryMap<V>, key: DefaultKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn fast_from<V: PartialEq>(pairs: SparseSecondaryMapIter<'_, V>) -> FastSparseSecondaryMap<V>
where
    V: Clone,
{
    pairs.map(|(k, v)| (k, v.clone())).collect()
}
