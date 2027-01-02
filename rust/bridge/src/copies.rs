//! Lists of borrows as results: Blood gets a copy of each.

use std::collections::{BTreeMap, btree_map};
pub use std::iter::Iterator;

/// What lends its keys and values.
pub struct Ledger<K, V>(BTreeMap<K, V>);

#[cfg_attr(blood, blood::expose)]
pub type CopyLedger<K: Ord, V> = Ledger<K, V>;

/// Its items are borrows, and `collect` is the one of the trait.
#[cfg_attr(blood, blood::expose(methods = [collect], traits = [Iterator]))]
pub type CopyKeys<'a, K, V> = btree_map::Keys<'a, K, V>;

impl<K: Ord, V> Ledger<K, V> {
    pub fn new() -> Self {
        Ledger(BTreeMap::new())
    }
    pub fn put(&mut self, key: K, value: V) {
        self.0.insert(key, value);
    }
    pub fn keys(&self) -> Vec<&K> {
        self.0.keys().collect()
    }
    pub fn walk(&self) -> CopyKeys<'_, K, V> {
        self.0.keys()
    }
    /// `collect`, where the caller says into what.
    pub fn gathered<'a, B: FromIterator<&'a V>>(&'a self) -> B {
        self.0.values().collect()
    }
    pub fn larger(&self, than: &K) -> Result<Vec<&V>, u32> {
        let all: Vec<_> = self.0.iter().filter(|(key, _)| *key > than).map(|(_, value)| value).collect();
        if all.is_empty() { Err(self.0.len() as u32) } else { Ok(all) }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn copied_words(text: &str) -> Vec<&str> {
    text.split(' ').collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn copied_places<'a>(text: &'a str, more: &'static str) -> Option<Vec<(usize, &'a str, &'static str)>> {
    let all: Vec<_> = text.split(' ').map(|word| (word.len(), word, more)).collect();
    (all.len() > 1).then_some(all)
}

#[cfg_attr(blood, blood::visible)]
pub fn copied_parts(bytes: &[u8], of: usize) -> Vec<&[u8]> {
    bytes.chunks(of).collect()
}

#[cfg_attr(blood, blood::visible)]
pub async fn copied_later(numbers: &[u64]) -> Vec<&u64> {
    std::future::ready(()).await;
    numbers.iter().rev().collect()
}
