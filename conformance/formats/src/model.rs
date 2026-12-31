//! The types of `e2e/formats/src/model_tests.blood` with `serde`'s own derives. Blood's have to accept the same texts,
//! write the same, and give the same errors.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
struct Numbers {
    a: u8,
    b: u16,
    c: u32,
    d: u64,
    e: i8,
    f: i16,
    g: i32,
    h: i64,
    i: f32,
    j: f64,
    k: char,
}

fn port() -> u16 {
    8080
}

fn roles() -> Vec<String> {
    vec!["guest".into(), "user".into()]
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    user_name: String,
    #[serde(rename = "port", alias = "p", default = "port")]
    listen_port: u16,
    #[serde(default = "roles")]
    all_roles: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    more: Vec<u8>,
    dark: Option<bool>,
}

#[derive(Serialize, Deserialize)]
struct Place {
    x: i64,
    y: Option<i64>,
}

#[derive(Serialize, Deserialize)]
struct Pin {
    label: String,
    #[serde(flatten)]
    at: Place,
}

/// Keeps the fields that it does not know.
#[derive(Serialize, Deserialize)]
struct Open {
    id: u32,
    #[serde(flatten)]
    at: Place,
    #[serde(flatten)]
    rest: BTreeMap<String, Vec<i8>>,
    last: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Notice {
    Log {
        level: u8,
        #[serde(flatten)]
        more: BTreeMap<String, Option<u8>>,
    },
    End,
}

#[derive(Serialize, Deserialize)]
enum Change {
    Set {
        #[serde(flatten)]
        all: BTreeMap<String, u8>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct Nest {
    inner: Vec<Nest>,
}

#[derive(Serialize, Deserialize)]
struct Lists {
    fixed: [i16; 3],
    pair: (String, Option<u8>),
    set: BTreeSet<u32>,
    map: BTreeMap<i32, Vec<bool>>,
    result: Result<u8, String>,
    nested: Option<Box<Lists>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Figure {
    Empty,
    RoundThing(f64),
    Line(i32, i32),
    Box { w: u8, h: u8 },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Event {
    Quit,
    Move(Place),
    Key { code: u32, repeat: Option<u8> },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", content = "c")]
enum Beside {
    None,
    One(u8),
    Two(u8, String),
    Named { a: bool },
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Either {
    Number(i64),
    Text(String),
    Both { a: u8, b: u8 },
    Many(Vec<Either>),
}

macro_rules! types {
    ($($name:literal: $type:ty;)*) => {
        /// Reads `text` as JSON of the type `name` and writes it again.
        #[cfg_attr(blood, blood::visible)]
        pub fn echo(name: &str, text: &str) -> Result<String, String> {
            match name {
                $($name => serde_json::from_str::<$type>(text)
                    .and_then(|value| serde_json::to_string(&value))
                    .map_err(|e| e.to_string()),)*
                _ => panic!("no type `{name}`"),
            }
        }
    };
}

types! {
    "Numbers": Numbers;
    "Config": Config;
    "Pin": Pin;
    "Open": Open;
    "Notice": Vec<Notice>;
    "Change": Vec<Change>;
    "Nest": Nest;
    "Lists": Lists;
    "Figure": Vec<Figure>;
    "Event": Vec<Event>;
    "Beside": Vec<Beside>;
    "Either": Vec<Either>;
    "Map": BTreeMap<String, Option<u8>>;
}
