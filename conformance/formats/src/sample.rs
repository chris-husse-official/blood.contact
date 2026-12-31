//! What `serde`'s own derives make of the types in `e2e/formats`, to compare with what Blood's make.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, PartialEq)]
enum Status {
    New,
    Paid(f64),
    Moved(i32, i32),
    Sent { by: String, days: u8 },
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Line {
    item_name: String,
    count: u32,
    price: f64,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Order {
    id: u64,
    change: i64,
    tiny: i8,
    express: bool,
    letter: char,
    buyer: Option<String>,
    seller: Option<String>,
    sizes: Vec<u16>,
    #[serde(rename = "history")]
    past: Vec<Status>,
    lines: Vec<Line>,
    tags: BTreeMap<String, i32>,
}

fn sample() -> Order {
    let line = |name: &str, count, price, note| Line { item_name: String::from(name), count, price, note };
    Order {
        id: 1 << 60,
        change: -5,
        tiny: i8::MIN,
        express: true,
        letter: '🦀',
        buyer: Some("Zoë \"Z\"\n".into()),
        seller: None,
        sizes: vec![0, 1, u16::MAX],
        past: vec![
            Status::New,
            Status::Paid(12.5),
            Status::Moved(-1, i32::MAX),
            Status::Sent { by: "rail".into(), days: 3 },
        ],
        lines: vec![line("你好", 2, 0.1, None), line("", u32::MAX, -0.0, Some("x".into()))],
        tags: BTreeMap::from([("a".into(), 1), ("b c".into(), -2)]),
    }
}

macro_rules! oracle {
    ($($format:literal: $write:expr, $read:expr;)*) => {
        /// The sample as Rust writes it.
        #[cfg_attr(blood, blood::visible)]
        pub fn sample_bytes(format: &str) -> Result<Vec<u8>, String> {
            match format {
                $($format => $write(&sample()).map(Vec::from).map_err(|e| e.to_string()),)*
                _ => Err(format!("no format `{format}`")),
            }
        }

        /// Whether Rust reads the sample out of `data`.
        #[cfg_attr(blood, blood::visible)]
        pub fn is_sample(format: &str, data: &[u8]) -> Result<bool, String> {
            let order: Order = match format {
                $($format => $read(data).map_err(|e| e.to_string())?,)*
                _ => return Err(format!("no format `{format}`")),
            };
            Ok(order == sample())
        }
    };
}

fn text(data: &[u8]) -> &str {
    std::str::from_utf8(data).unwrap_or("not UTF-8")
}

oracle! {
    "json": serde_json::to_string, serde_json::from_slice;
    "toml": toml::to_string, |data| toml::from_str(text(data));
    "yaml": serde_yaml_ng::to_string, serde_yaml_ng::from_slice;
    "msgpack": rmp_serde::to_vec_named, rmp_serde::from_slice;
    "postcard": postcard::to_stdvec, postcard::from_bytes;
    "bincode": bincode::serialize, bincode::deserialize;
}
