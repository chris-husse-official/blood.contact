//! Serde for types of Rust, and for values of Blood in more than one way.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::fmt::Display;

/// Only Rust sees its fields.
#[derive(Serialize, Deserialize)]
#[cfg_attr(blood, blood::visible)]
pub struct Pass {
    number: u32,
    holder: String,
}

impl Pass {
    pub fn new(number: u32, holder: String) -> Pass {
        Pass { number, holder }
    }

    pub fn holder(&self) -> &str {
        &self.holder
    }
}

#[derive(Serialize, Deserialize)]
pub struct Drawer<K: Ord, V>(BTreeMap<K, V>);

/// Holds values of Blood, and serde writes and reads it.
#[cfg_attr(blood, blood::expose)]
pub type DrawerOf<K: Ord + Serialize + DeserializeOwned, V: Serialize + DeserializeOwned> = Drawer<K, V>;

impl<K: Ord, V> Drawer<K, V> {
    pub fn new() -> Self {
        Drawer(BTreeMap::new())
    }

    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        self.0.insert(key, value)
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.0.get(key)
    }
}

#[cfg_attr(blood, blood::expose(with = [to_string(T = _), to_string(T = Pass), to_string(T = DrawerOf), to_string(T = Receipt)]))]
pub use serde_json::to_string;

/// Reads values, and keeps one beside the last error.
pub struct Reads<S> {
    beside: S,
}

#[cfg_attr(blood, blood::expose(with = [read(T = _), read(T = Pass), read(T = (Pass, u8)), read(T = Receipt)]))]
pub type ReadsOf<S> = Reads<S>;

impl<S> Reads<S> {
    pub fn new(beside: S) -> Self {
        Reads { beside }
    }

    pub fn read<T: DeserializeOwned>(&self, text: &str) -> Result<T, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    pub fn beside(&self) -> &S {
        &self.beside
    }
}

#[cfg_attr(blood, blood::expose(with = [from_str(T = _), from_str(T = Pass), from_str(T = DrawerOf)]))]
pub use serde_json::from_str;

/// Data that crosses, and that has a form of its own in serde.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
#[cfg_attr(blood, blood::visible)]
pub struct Receipt {
    pub number: u32,
    pub lines: Vec<String>,
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

// A value of Blood inside of something.

#[cfg_attr(blood, blood::visible)]
pub fn json_of_options<T: Serialize>(all: Vec<Option<T>>) -> String {
    json(&all)
}

#[cfg_attr(blood, blood::visible)]
pub fn json_of_pair<T: Serialize>(pair: (T, u8)) -> String {
    json(&pair)
}

#[cfg_attr(blood, blood::visible)]
pub fn rows_of_json<T: DeserializeOwned>(text: &str) -> Result<Vec<Vec<T>>, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

#[cfg_attr(blood, blood::visible)]
pub fn pairs_of_json<T: DeserializeOwned, U: DeserializeOwned>(text: &str) -> Result<Vec<(T, Option<U>)>, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// Turns the list around, and says what it was.
#[cfg_attr(blood, blood::visible)]
pub fn json_then_turned<T: Serialize>(all: &mut [T]) -> String {
    let before = json(&all);
    all.reverse();
    before
}

// And beside other bounds.

#[cfg_attr(blood, blood::visible)]
pub fn json_of_default<T: Serialize + Default>() -> (String, T) {
    (json(&T::default()), T::default())
}

#[cfg_attr(blood, blood::visible)]
pub fn json_and_text<T: Serialize + Display>(value: &T) -> String {
    format!("{} is {value}", json(value))
}

#[cfg_attr(blood, blood::visible)]
pub fn read_or_default<T: DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_str(text).unwrap_or_default()
}
