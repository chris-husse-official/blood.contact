//! `serde_json`: its own `Value` as a recursive enum of Blood, and a typed document read by code that `serde` derives.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The crate's own type, with its variants, and `serde_json::Map` as a map that keeps its order.
#[cfg_attr(blood, blood::expose(data, methods = []))]
pub use serde_json::Value;

/// The fields of a `Number` are private, so Blood gets a [`Num`] in its place.
#[cfg_attr(blood, blood::expose(as = Num))]
pub use serde_json::Number;

/// The three forms that a number in JSON has in `serde_json`.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug)]
pub enum Num {
    /// Not negative
    Whole(u64),
    Negative(i64),
    Float(f64),
}

impl From<&Number> for Num {
    fn from(n: &Number) -> Num {
        match (n.as_u64(), n.as_i64(), n.as_f64()) {
            (Some(n), ..) => Num::Whole(n),
            (_, Some(n), _) => Num::Negative(n),
            (.., n) => Num::Float(n.expect("a number is one of the three")),
        }
    }
}

impl From<Num> for Number {
    fn from(n: Num) -> Number {
        match n {
            Num::Whole(n) => n.into(),
            Num::Negative(n) => n.into(),
            Num::Float(n) => Number::from_f64(n).expect("JSON has no infinity and no NaN"),
        }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn parse(text: &str) -> Result<Value, serde_json::Error> {
    serde_json::from_str(text)
}

#[cfg_attr(blood, blood::visible)]
pub fn to_string(value: &Value) -> String {
    value.to_string()
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub name: String,
    pub port: u16,
    #[serde(default)]
    pub verbose: bool,
    pub ratio: Option<f64>,
    pub servers: Vec<Server>,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub limits: HashMap<String, Vec<u32>>,
    #[serde(default)]
    pub next: Option<Box<Config>>,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    pub address: (u8, u8, u8, u8),
    pub role: Role,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Role {
    Primary,
    Replica { of: String, lag: Option<u32> },
}

#[cfg_attr(blood, blood::visible)]
pub fn read_config(text: &str) -> Result<Config, serde_json::Error> {
    serde_json::from_str(text)
}

#[cfg_attr(blood, blood::visible)]
pub fn write_config(config: &Config) -> Result<String, serde_json::Error> {
    serde_json::to_string(config)
}

/// Arrays in arrays, `depth` of them. `serde_json` reads 127 at most, but anyone can build more.
#[cfg_attr(blood, blood::visible)]
pub fn nested(depth: usize) -> Value {
    (0..depth).fold(Value::Null, |inner, _| Value::Array(vec![inner]))
}

/// The same document, read and printed by Rust alone.
#[cfg_attr(blood, blood::visible)]
pub fn oracle(text: &str) -> Result<String, serde_json::Error> {
    serde_json::from_str::<Value>(text).map(|value| value.to_string())
}
