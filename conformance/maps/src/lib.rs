//! Exposes `indexmap`, whose types are all generic: a `pub type` gives each its parameters and its name in Blood.
//! `Counts` owns its keys. Those of `Words` stay in the text that they were found in. The functions wrap what is
//! generic or takes a `String`.

use indexmap::{map, set, IndexMap, IndexSet};

#[cfg_attr(blood, blood::expose(methods = [
    new, with_capacity, capacity, len, is_empty, clear, truncate, reverse, sort_keys, swap_indices, keys, values,
    iter, first,
    duplicate, eq, default, sort_by, retain,
]))]
pub type Counts = IndexMap<String, u64>;

#[cfg_attr(blood, blood::expose)]
pub type Names<'a> = map::Keys<'a, String, u64>;

#[cfg_attr(blood, blood::expose)]
pub type Values<'a> = map::Values<'a, String, u64>;

/// Its items are pairs: the name stays in Rust, the number is a copy.
#[cfg_attr(blood, blood::expose)]
pub type Entries<'a> = map::Iter<'a, String, u64>;

/// Adds to the number of `name`. A name is only copied when it is new.
#[cfg_attr(blood, blood::visible)]
pub fn add(counts: &mut Counts, name: &str, by: u64) -> u64 {
    match counts.get_mut(name) {
        Some(count) => {
            *count += by;
            *count
        }
        None => {
            counts.insert(name.into(), by);
            by
        }
    }
}

/// The number of `name`, which `make` gives if there is none yet.
#[cfg_attr(blood, blood::visible)]
pub fn get_or_insert_with(counts: &mut Counts, name: &str, make: impl FnOnce() -> u64) -> u64 {
    *counts.entry(name.into()).or_insert_with(make)
}

#[cfg_attr(blood, blood::visible)]
pub fn get(counts: &Counts, name: &str) -> Option<u64> {
    counts.get(name).copied()
}

#[cfg_attr(blood, blood::visible)]
pub fn remove(counts: &mut Counts, name: &str) -> Option<u64> {
    counts.shift_remove(name)
}

#[cfg_attr(blood, blood::visible)]
pub fn name_at(counts: &Counts, index: usize) -> Option<&str> {
    counts.get_index(index).map(|(name, _)| name.as_str())
}

/// The most frequent names first.
#[cfg_attr(blood, blood::visible)]
pub fn sort_by_count(counts: &mut Counts) {
    counts.sort_by(|a, m, b, n| n.cmp(m).then_with(|| a.cmp(b)));
}

#[cfg_attr(blood, blood::expose(methods = [len, first, last, get_index, iter, duplicate, eq]))]
pub type Words<'t> = IndexSet<&'t str>;

#[cfg_attr(blood, blood::expose)]
pub type EachWord<'a, 't> = set::Iter<'a, &'t str>;

/// The different words of `text`, in the order in which they come.
#[cfg_attr(blood, blood::visible)]
pub fn words(text: &str) -> Words<'_> {
    text.split_whitespace().collect()
}
