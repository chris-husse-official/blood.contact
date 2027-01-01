//! `DenseSlotMap`, its iterators, and what has no such name.

use crate::keys::SavedKey;
use crate::{DefaultKey, JsonError};
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use std::iter::IntoIterator;
use upstream::dense;

#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type DenseSlotMap<V> = upstream::DenseSlotMap<DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapIter<'a, V> = dense::Iter<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapIterMut<'a, V> = dense::IterMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapKeys<'a, V> = dense::Keys<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapValues<'a, V> = dense::Values<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapValuesMut<'a, V> = dense::ValuesMut<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapDrain<'a, V> = dense::Drain<'a, DefaultKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type DenseSlotMapIntoIter<V> = dense::IntoIter<DefaultKey, V>;

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn dense_at<V>(map: &DenseSlotMap<V>, key: DefaultKey) -> &V {
    &map[key]
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn dense_at_mut<V>(map: &mut DenseSlotMap<V>, key: DefaultKey) -> &mut V {
    &mut map[key]
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn dense_get_disjoint_mut_2<V>(
    map: &mut DenseSlotMap<V>,
    a: DefaultKey,
    b: DefaultKey,
) -> Option<(&mut V, &mut V)> {
    map.get_disjoint_mut([a, b]).map(|[a, b]| (a, b))
}

/// By hand: const-generics.
#[cfg_attr(blood, blood::visible)]
pub fn dense_get_disjoint_mut_3<V>(
    map: &mut DenseSlotMap<V>,
    a: DefaultKey,
    b: DefaultKey,
    c: DefaultKey,
) -> Option<(&mut V, &mut V, &mut V)> {
    map.get_disjoint_mut([a, b, c]).map(|[a, b, c]| (a, b, c))
}

/// The same for values that serde can write, with a key of its own: one type has one name in Blood, and with that one set
/// of bounds.
#[cfg_attr(blood, blood::expose(methods = [with_key, insert, remove, get, contains_key, insert_with_key, drain, iter, len, values]))]
pub type SavedDenseSlotMap<V: Serialize + DeserializeOwned> = upstream::DenseSlotMap<SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedDenseSlotMapValues<'a, V: Serialize + DeserializeOwned> = dense::Values<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedDenseSlotMapDrain<'a, V: Serialize + DeserializeOwned> = dense::Drain<'a, SavedKey, V>;
#[cfg_attr(blood, blood::expose)]
pub type SavedDenseSlotMapIter<'a, V: Serialize + DeserializeOwned> = dense::Iter<'a, SavedKey, V>;

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn dense_to_json<V: Serialize + DeserializeOwned>(
    map: &SavedDenseSlotMap<V>,
) -> Result<String, JsonError> {
    serde_json::to_string(map)
}

/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub fn dense_from_json<V: Serialize + DeserializeOwned>(
    text: &str,
) -> Result<SavedDenseSlotMap<V>, JsonError> {
    serde_json::from_str(text)
}

/// By hand: not-replaced.
#[cfg_attr(blood, blood::visible)]
pub fn saved_dense_at_mut<V: Serialize + DeserializeOwned>(
    map: &mut SavedDenseSlotMap<V>,
    key: SavedKey,
) -> &mut V {
    &mut map[key]
}
