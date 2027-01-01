//! Many values of one type: tables, and texts with one value after the other.

use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;

#[cfg_attr(blood, blood::visible)]
pub fn to_csv<T: Serialize>(rows: &[T]) -> Result<String, String> {
    let mut to = csv::Writer::from_writer(Vec::new());
    rows.iter().try_for_each(|row| to.serialize(row)).map_err(|e| e.to_string())?;
    let bytes = to.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[cfg_attr(blood, blood::visible)]
pub fn from_csv<T: DeserializeOwned>(text: &str) -> Result<Vec<T>, String> {
    csv::Reader::from_reader(text.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())
}

/// The rows that are one JSON value with the first, in reverse: each is written, compared and moved.
#[cfg_attr(blood, blood::visible)]
pub fn reversed<T: Serialize + Clone>(rows: Vec<T>) -> Option<Vec<T>> {
    let first = serde_json::to_string(rows.first()?).ok()?;
    let is_same = |row: &T| serde_json::to_string(row).is_ok_and(|row| row == first);
    let (same, others): (Vec<T>, Vec<T>) = rows.into_iter().rev().partition(is_same);
    Some([others, same].concat())
}

/// JSON values one after the other, each of the type that is asked for: `serde_json::Deserializer::into_iter`.
#[cfg_attr(blood, blood::visible)]
pub struct JsonStream {
    text: String,
    at: usize,
}

impl JsonStream {
    pub fn new(text: String) -> JsonStream {
        JsonStream { text, at: 0 }
    }

    /// `None` at the end. After an error it goes on behind the line.
    #[allow(clippy::should_implement_trait)]
    pub fn next<T: DeserializeOwned>(&mut self) -> Result<Option<T>, serde_json::Error> {
        let rest = self.text[self.at..].trim_start();
        self.at = self.text.len() - rest.len();
        let mut values = serde_json::Deserializer::from_str(rest).into_iter::<T>();
        let next = values.next().transpose();
        self.at += match &next {
            Ok(_) => values.byte_offset(),
            Err(_) => rest.find('\n').map_or(rest.len(), |end| end + 1),
        };
        next
    }

    pub fn push<T: Serialize>(&mut self, value: &T) -> Result<(), serde_json::Error> {
        self.text += &serde_json::to_string(value)?;
        self.text.push('\n');
        Ok(())
    }

    pub fn rest(&self) -> &str {
        &self.text[self.at..]
    }
}

/// Keeps values of any types, as a cache does.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Store(HashMap<String, serde_json::Value>);

impl Store {
    pub fn new() -> Store {
        Store::default()
    }

    /// The value that was there before.
    pub fn put<T: Serialize, Old: DeserializeOwned>(
        &mut self,
        key: String,
        value: T,
    ) -> Result<Option<Old>, String> {
        let value = serde_json::to_value(value).map_err(|e| e.to_string())?;
        self.0.insert(key, value).map(serde_json::from_value).transpose().map_err(|e| e.to_string())
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.0.get(key).and_then(|value| T::deserialize(value).ok())
    }
}

/// Stores that are lent one by one.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Stores([Store; 2]);

impl Stores {
    pub fn new() -> Stores {
        Stores::default()
    }

    pub fn at(&self, i: usize) -> Option<&Store> {
        self.0.get(i)
    }

    pub fn at_mut(&mut self, i: usize) -> &mut Store {
        &mut self.0[i]
    }
}

/// Has a type parameter of its own, which the `pub type` fills. That of a method is Blood's.
pub struct Log<F> {
    write: F,
    lines: Vec<String>,
}

impl<F: Fn(&serde_json::Value) -> String> Log<F> {
    pub fn add<T: Serialize>(&mut self, value: T) -> Result<usize, serde_json::Error> {
        self.lines.push((self.write)(&serde_json::to_value(value)?));
        Ok(self.lines.len())
    }

    pub fn last<T: DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_str(self.lines.last()?).ok()
    }
}

#[cfg_attr(blood, blood::expose)]
pub type PrettyLog = Log<fn(&serde_json::Value) -> String>;

#[cfg_attr(blood, blood::visible)]
pub fn pretty_log() -> PrettyLog {
    Log { write: |value| format!("{value:#}"), lines: Vec::new() }
}

/// Values of a type that Blood gives, each under a key of any type that serde knows.
pub struct Keyed<T>(Vec<(String, T)>);

#[cfg_attr(blood, blood::expose)]
pub type Shelf<T> = Keyed<T>;

#[cfg_attr(blood, blood::visible)]
pub fn shelf<T>() -> Shelf<T> {
    Keyed(Vec::new())
}

impl<T: PartialEq> Keyed<T> {
    pub fn put<K: Serialize>(&mut self, key: &K, value: T) -> Result<(), serde_json::Error> {
        self.0.push((serde_json::to_string(key)?, value));
        Ok(())
    }

    pub fn key_of<K: DeserializeOwned>(&self, value: &T) -> Option<K> {
        self.0.iter().find(|(_, x)| x == value).and_then(|(key, _)| serde_json::from_str(key).ok())
    }
}

/// Has values of a type that Blood gives, and Rust writes and reads all of it.
#[derive(Serialize, serde::Deserialize)]
pub struct Cached<T> {
    puts: u32,
    entries: std::collections::BTreeMap<String, T>,
}

/// A `u16` is written and read by serde itself.
#[cfg_attr(blood, blood::expose(exact = [u16]))]
#[allow(type_alias_bounds)]
pub type Cache<T: Serialize + DeserializeOwned> = Cached<T>;

impl<T: Serialize + DeserializeOwned> Cached<T> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Cached<T> {
        Cached { puts: 0, entries: Default::default() }
    }

    pub fn put(&mut self, key: String, value: T) -> Option<T> {
        self.puts += 1;
        self.entries.insert(key, value)
    }

    pub fn get(&self, key: &str) -> Option<&T> {
        self.entries.get(key)
    }

    pub fn save(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn load(text: &str) -> Result<Cached<T>, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// A value from one format as part of another.
    pub fn put_json(&mut self, key: String, json: &str) -> Result<(), serde_json::Error> {
        let value = serde_json::from_str(json)?;
        self.entries.insert(key, value);
        Ok(())
    }
}

/// On a thread of its own, which Blood has never seen.
#[cfg_attr(blood, blood::visible)]
pub fn save_elsewhere<T: Serialize + Sync>(cache: &Cache<T>) -> Result<Vec<u8>, String> {
    let write = || rmp_serde::to_vec_named(cache).map_err(|e| e.to_string());
    // Wasm has no threads.
    if cfg!(target_family = "wasm") {
        return write();
    }
    std::thread::scope(|scope| scope.spawn(write).join()).map_err(|_| "it panicked".to_string())?
}

/// Needs more of a value than serde alone.
#[cfg_attr(blood, blood::visible)]
pub fn larger_as_json<T: Serialize + PartialOrd>(a: T, b: T) -> Result<String, serde_json::Error> {
    serde_json::to_string(if a > b { &a } else { &b })
}

/// Reads each line, and asks before it reads the next one.
#[cfg_attr(blood, blood::visible)]
pub fn load_lines<T: Serialize + DeserializeOwned>(
    lines: &str,
    mut wanted: impl FnMut(&str) -> bool,
) -> Result<Cache<T>, serde_json::Error> {
    let mut cache = Cached::new();
    for (i, line) in lines.lines().enumerate() {
        if wanted(line) {
            cache.put(i.to_string(), serde_json::from_str(line)?);
        }
    }
    Ok(cache)
}
