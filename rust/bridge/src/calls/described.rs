//! Closures that get or give a value of which serde knows the parts.

use serde::{Serialize, de::DeserializeOwned};

/// Makes each value, and writes it.
#[cfg_attr(blood, blood::visible)]
pub fn written_of<T: Serialize>(n: u64, make: impl Fn(u64) -> T) -> Result<String, String> {
    serde_json::to_string(&(0..n).map(make).collect::<Vec<_>>()).map_err(|error| error.to_string())
}

/// Reads the values, and the closure gets each.
#[cfg_attr(blood, blood::visible)]
pub fn each_read<T: DeserializeOwned>(text: &str, mut f: impl FnMut(T)) -> Result<u64, String> {
    let all: Vec<T> = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let count = all.len() as u64;
    all.into_iter().for_each(&mut f);
    Ok(count)
}

/// A value that goes through a closure and a text.
#[cfg_attr(blood, blood::visible)]
pub fn changed_text<T: Serialize + DeserializeOwned>(text: &str, change: &dyn Fn(&T) -> Option<T>) -> Option<String> {
    let value = serde_json::from_str(text).ok()?;
    serde_json::to_string(&change(&value)?).ok()
}
