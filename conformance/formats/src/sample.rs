//! What the derives of `serde` and `borsh` make of the types in `e2e/formats`, to compare with what Blood's make.

use borsh::io::{Read, Write};
use borsh::{BorshDeserialize, BorshSerialize};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, BorshSerialize, BorshDeserialize, PartialEq)]
enum Status {
    New,
    Paid(f64),
    Moved(i32, i32),
    Sent { by: String, days: u8 },
}

#[derive(Serialize, Deserialize, BorshSerialize, BorshDeserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Line {
    item_name: String,
    count: u32,
    price: f64,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Serialize, Deserialize, BorshSerialize, BorshDeserialize, PartialEq)]
struct Order {
    id: u64,
    change: i64,
    tiny: i8,
    express: bool,
    #[borsh(serialize_with = "write_letter", deserialize_with = "read_letter")]
    letter: char,
    buyer: Option<String>,
    seller: Option<String>,
    sizes: Vec<u16>,
    #[serde(rename = "history")]
    past: Vec<Status>,
    lines: Vec<Line>,
    tags: BTreeMap<String, i32>,
}

/// borsh has no character, and so each of its users decides: here it is its number.
fn write_letter<W: Write>(letter: &char, writer: &mut W) -> borsh::io::Result<()> {
    BorshSerialize::serialize(&u32::from(*letter), writer)
}

fn read_letter<R: Read>(reader: &mut R) -> borsh::io::Result<char> {
    Ok(char::from_u32(u32::deserialize_reader(reader)?).unwrap_or_default())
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
    "borsh": borsh::to_vec, borsh::from_slice;
}

#[derive(Serialize, Deserialize)]
struct Row {
    id: u64,
    name: String,
    price: f64,
    active: bool,
    note: Option<String>,
    sizes: Vec<u32>,
}

/// The nanoseconds that Rust takes at best to read `text` as a list of rows, and to write that again.
#[cfg_attr(blood, blood::visible)]
pub fn time_rows(text: &str, runs: u32, write: bool) -> u64 {
    let rows: Vec<Row> = serde_json::from_str(text).unwrap();
    let time = |run: &dyn Fn() -> usize| {
        let start = std::time::Instant::now();
        std::hint::black_box(run());
        start.elapsed().as_nanos() as u64
    };
    let reads = || serde_json::from_str::<Vec<Row>>(text).unwrap().len();
    let writes = || serde_json::to_string(&rows).unwrap().len();
    (0..runs).map(|_| if write { time(&writes) } else { time(&reads) }).min().unwrap()
}
