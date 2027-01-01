//! `driver/src/serde_bridge.rs` against serde's own derive: a type described as Blood describes it must give the same
//! bytes in every format, accept the same input, and refuse the rest with the same words.

extern crate serde;
extern crate std as rt;

#[path = "../../../driver/src/serde_bridge.rs"]
#[allow(dead_code)]
mod serde_bridge;

use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, IntoDeserializer, MapAccess, SeqAccess, Visitor,
};
use serde::{Deserialize, Serialize};
use serde_bridge::{Blood, Shape, describe, expect, known, shape};
use std::collections::BTreeMap;
use std::fmt::Debug;

type Value = Blood<'static, 0>;

// ---- descriptions, as `std.serde.Shapes` makes them

#[derive(Default)]
struct Shapes {
    nodes: Vec<Vec<u64>>,
    text: String,
}

const BOOL: u64 = 1;
const U8: u64 = 2;
const U32: u64 = 4;
const U64: u64 = 5;
const I8: u64 = 6;
const I32: u64 = 8;
const I64: u64 = 9;
const F32: u64 = 10;
const F64: u64 = 11;
const CHAR: u64 = 12;
const STR: u64 = 13;

const MAY_MISS: u64 = 1;
const BY_NAME_ONLY: u64 = 2;

type Field = (&'static str, &'static str, u64, u64);

impl Shapes {
    fn add(&mut self, node: &[u64]) -> u64 {
        self.nodes.push(node.to_vec());
        self.nodes.len() as u64 - 1
    }

    fn text(&mut self, text: &str) -> [u64; 2] {
        let start = self.text.len();
        self.text.push_str(text);
        [start as u64, text.len() as u64]
    }

    fn fields(&mut self, node: &mut Vec<u64>, flags: u64, fields: &[Field]) {
        node.extend([flags, fields.len() as u64]);
        for (name, alias, about, of) in fields {
            node.extend(self.text(name));
            node.extend(self.text(alias));
            node.extend([*about, *of]);
        }
    }

    fn structure(&mut self, name: &str, flags: u64, fields: &[Field]) -> u64 {
        let mut node = vec![20];
        node.extend(self.text(name));
        self.fields(&mut node, flags, fields);
        self.add(&node)
    }

    /// Each variant with its form and fields.
    fn variants(
        &mut self,
        name: &str,
        flags: u64,
        tags: [&str; 2],
        all: &[(&str, u64, u64, &[Field])],
    ) -> u64 {
        let mut node = vec![21];
        node.extend(self.text(name));
        node.push(flags);
        node.extend(self.text(tags[0]));
        node.extend(self.text(tags[1]));
        node.push(all.len() as u64);
        for (name, form, flags, fields) in all {
            node.extend(self.text(name));
            node.push(*form);
            self.fields(&mut node, *flags, fields);
        }
        self.add(&node)
    }

    fn finish(self, id: u64, root: u64) -> &'static Shape {
        let mut words = vec![root, self.nodes.len() as u64];
        for node in &self.nodes {
            words.push(node.len() as u64);
            words.extend(node);
        }
        let handle = describe(id, 0, &words, &self.text);
        assert_eq!(handle, known(id, 0));
        unsafe { shape(handle) }
    }
}

// ---- the formats

struct Format {
    name: &'static str,
    /// Structs can be lists of values without names in it.
    binary: bool,
}

trait Both: Serialize + DeserializeOwned {}
impl<T: Serialize + DeserializeOwned> Both for T {}

const FORMATS: [Format; 8] = [
    Format { name: "json", binary: false },
    Format { name: "pretty json", binary: false },
    Format { name: "yaml", binary: false },
    Format { name: "msgpack", binary: true },
    Format { name: "named msgpack", binary: false },
    Format { name: "toml", binary: false },
    Format { name: "postcard", binary: true },
    Format { name: "bincode", binary: true },
];

fn write<T: Serialize>(format: &Format, x: &T) -> Result<Vec<u8>, String> {
    fn text<E: ToString>(r: Result<String, E>) -> Result<Vec<u8>, String> {
        r.map(String::into_bytes).map_err(|e| e.to_string())
    }
    match format.name {
        "json" => text(serde_json::to_string(x)),
        "pretty json" => text(serde_json::to_string_pretty(x)),
        "yaml" => text(serde_yaml_ng::to_string(x)),
        "msgpack" => rmp_serde::to_vec(x).map_err(|e| e.to_string()),
        "named msgpack" => rmp_serde::to_vec_named(x).map_err(|e| e.to_string()),
        "toml" => text(toml::to_string(x)),
        "postcard" => postcard::to_stdvec(x).map_err(|e| e.to_string()),
        _ => bincode::serialize(x).map_err(|e| e.to_string()),
    }
}

fn read<T: DeserializeOwned>(format: &Format, bytes: &[u8]) -> Result<T, String> {
    let text = || std::str::from_utf8(bytes).unwrap();
    match format.name {
        "json" | "pretty json" => serde_json::from_slice(bytes).map_err(|e| e.to_string()),
        "yaml" => serde_yaml_ng::from_str(text()).map_err(|e| e.to_string()),
        "msgpack" | "named msgpack" => rmp_serde::from_slice(bytes).map_err(|e| e.to_string()),
        "toml" => toml::from_str(text()).map_err(|e| e.to_string()),
        "postcard" => postcard::from_bytes(bytes).map_err(|e| e.to_string()),
        _ => bincode::deserialize(bytes).map_err(|e| e.to_string()),
    }
}

fn read_blood(format: &Format, shape: &'static Shape, bytes: &[u8]) -> Result<Value, String> {
    let _expected = expect::<0>(shape);
    read(format, bytes)
}

/// What the value is, however it came. An `Option` that is not there gets its `None` only in Blood, so none is shown.
fn plain<T: Serialize>(x: &T) -> serde_json::Value {
    fn strip(x: &mut serde_json::Value) {
        match x {
            serde_json::Value::Object(all) => {
                all.retain(|_, x| !x.is_null());
                all.values_mut().for_each(strip);
            }
            serde_json::Value::Array(all) => all.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut x = serde_json::to_value(x).unwrap();
    strip(&mut x);
    x
}

/// The value is the same as an element of a list that crosses as one, lent and copied, and after it came back.
#[track_caller]
fn in_a_list(shape: &'static Shape, value: &Value) {
    fn json(x: &Blood<'_, 0>) -> Result<String, String> {
        serde_json::to_string(x).map_err(|e| e.to_string())
    }
    let (words, text) = Value::all_taken(vec![value.clone(); 3], shape);
    let len = value.clone().taken(shape).1.len();
    assert_eq!((words[0], text.len()), (3, 3 * len));
    for all in [Blood::all_lent(shape, &words, &text), Blood::all_owned(shape, &words, &text)] {
        assert_eq!(all.len(), 3);
        all.iter().for_each(|x| assert_eq!(json(x), json(value)));
        assert_eq!(Blood::all_taken(all, shape), (words.clone(), text.clone()));
    }
    // What the library keeps of one does not hold the text of all.
    let kept: Vec<Value> = Blood::all_owned(shape, &words, &text);
    kept.into_iter().for_each(|x| assert_eq!(x.taken(shape).1.len(), len));
}

/// A value goes through every format in both directions as serde's derive has it.
#[track_caller]
fn same<T: Both + PartialEq + Debug>(shape: &'static Shape, x: &T) {
    let json = serde_json::to_vec(x).unwrap();
    let first = read_blood(&FORMATS[0], shape, &json).unwrap();
    in_a_list(shape, &first);
    for format in &FORMATS {
        let theirs = write(format, x);
        assert_eq!(write(format, &first), theirs, "{}, writing {x:?}", format.name);
        let Ok(bytes) = theirs else { continue };
        let back = read::<T>(format, &bytes);
        let ours = read_blood(format, shape, &bytes);
        match (back, ours) {
            (Ok(back), Ok(ours)) => {
                assert_eq!(&back, x, "{}", format.name);
                assert_eq!(plain(&ours), plain(x), "{}, reading {x:?}", format.name);
            }
            // serde cannot read everything that it writes in a binary format. If the bridge can, it must be right.
            (Err(_), Ok(ours)) if format.binary => assert_eq!(plain(&ours), plain(x), "{}", format.name),
            (back, ours) => {
                assert!(format.binary, "{}: {back:?} {ours:?}", format.name);
                assert_eq!(back.err(), ours.err(), "{}, reading {x:?}", format.name);
            }
        }
    }
}

/// JSON gives the same value or the same error.
#[track_caller]
fn same_json<T: Both + Debug>(shape: &'static Shape, json: &[u8]) {
    same_json_but::<T>(shape, json, |ours, theirs| ours == theirs);
}

/// serde first keeps the whole value where its type is inside it, and then has lost where an error is. The bridge reads
/// on if it can, so it finds the first error, and knows the line.
fn by_outcome(_: &str, _: &str) -> bool {
    true
}

#[track_caller]
fn same_json_but<T: Both + Debug>(shape: &'static Shape, json: &[u8], agree: fn(&str, &str) -> bool) {
    same_leniently::<T>(shape, json);
    let theirs = serde_json::from_slice::<T>(json).map(|x| plain(&x));
    let ours = read_blood(&FORMATS[0], shape, json);
    ours.iter().for_each(|x| in_a_list(shape, x));
    let ours = ours.map(|x| plain(&x));
    let theirs = theirs.map_err(|e| e.to_string());
    match (&ours, &theirs) {
        (Err(ours), Err(theirs)) if agree(ours, theirs) => {}
        _ => assert_eq!(ours, theirs, "{}", String::from_utf8_lossy(json)),
    }
}

/// Small, and the same in every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

/// The input, damaged in many ways: bytes and tokens removed, doubled, swapped and replaced.
#[track_caller]
fn damaged<T: Both + Debug>(shape: &'static Shape, json: &str) {
    damaged_but::<T>(shape, json, |ours, theirs| ours == theirs);
}

#[track_caller]
fn damaged_but<T: Both + Debug>(shape: &'static Shape, json: &str, agree: fn(&str, &str) -> bool) {
    same_json::<T>(shape, json.as_bytes());
    let mut random = Random(json.len() as u64);
    let tokens: Vec<&str> = json.split_inclusive(['{', '}', '[', ']', ',', ':']).collect();
    let odd = [
        "null",
        "{}",
        "[]",
        "\"x\"",
        "-1",
        "1e999",
        "300",
        "1.5",
        "true",
        "}",
        "]",
        "\"\\ud800\"",
        "99999999999999999999",
    ];
    for _ in 0..3000 {
        let mut now: Vec<&str> = tokens.clone();
        for _ in 0..1 + random.below(3) {
            let (i, j) = (random.below(now.len()), random.below(now.len()));
            match random.below(5) {
                0 => now[i] = "",
                1 => now[i] = now[j],
                2 => now.swap(i, j),
                3 => now.insert(i, odd[random.below(odd.len())]),
                _ => now[i] = odd[random.below(odd.len())],
            }
        }
        same_json_but::<T>(shape, now.concat().as_bytes(), agree);
        let mut bytes = json.as_bytes().to_vec();
        let i = random.below(bytes.len());
        match random.below(3) {
            0 => bytes.truncate(i),
            1 => bytes[i] = random.below(256) as u8,
            _ => bytes[i] ^= 1 << random.below(8),
        }
        same_json_but::<T>(shape, &bytes, agree);
    }
}

/// Whatever the bytes are, there is a value or an error, and both sides agree on which.
fn noise<T: Both + Debug>(shape: &'static Shape, x: &T) {
    let mut random = Random(7);
    for format in FORMATS.iter().filter(|f| !matches!(f.name, "yaml" | "toml")) {
        let Ok(bytes) = write(format, x) else { continue };
        for _ in 0..2000 {
            let mut bytes = bytes.clone();
            for _ in 0..1 + random.below(3) {
                let i = random.below(bytes.len());
                bytes[i] = random.below(256) as u8;
            }
            let theirs = read::<T>(format, &bytes).is_ok();
            assert_eq!(read_blood(format, shape, &bytes).is_ok(), theirs, "{}: {bytes:?}", format.name);
        }
    }
}

// ---- a format that keeps what it could read

/// A JSON value from which a list or a map ends at the first part that is wrong, as one that is still being written has
/// it. If `cut`, their last part does not count either, though it could be read.
#[derive(Clone, Copy)]
struct Lenient<'a> {
    value: &'a serde_json::Value,
    cut: bool,
}

struct Parts<'a, I> {
    left: I,
    value: Option<&'a serde_json::Value>,
    cut: bool,
}

/// What the visitor made of a part, unless it does not count.
fn if_whole<T>(part: Result<T, serde_json::Error>, is_last: bool, cut: bool) -> Option<T> {
    part.ok().filter(|_| !(is_last && cut))
}

impl<'de, 'a, I: ExactSizeIterator<Item = &'a serde_json::Value>> SeqAccess<'de> for Parts<'a, I> {
    type Error = serde_json::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Self::Error> {
        let Some(value) = self.left.next() else { return Ok(None) };
        Ok(if_whole(seed.deserialize(Lenient { value, cut: self.cut }), self.left.len() == 0, self.cut))
    }
}

impl<'de, 'a, I: ExactSizeIterator<Item = (&'a String, &'a serde_json::Value)>> MapAccess<'de>
    for Parts<'a, I>
{
    type Error = serde_json::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error> {
        let Some((key, value)) = self.left.next() else { return Ok(None) };
        self.value = Some(value);
        let key = seed.deserialize(key.as_str().into_deserializer());
        Ok(if_whole(key, self.left.len() == 0, self.cut))
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Self::Error> {
        seed.deserialize(Lenient { value: self.value.take().unwrap(), cut: self.cut })
    }
}

impl<'de> Deserializer<'de> for Lenient<'_> {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Self::Error> {
        let cut = self.cut;
        match self.value {
            serde_json::Value::Array(all) => v.visit_seq(Parts { left: all.iter(), value: None, cut }),
            serde_json::Value::Object(all) => v.visit_map(Parts { left: all.iter(), value: None, cut }),
            other => other.clone().deserialize_any(v),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Self::Error> {
        if self.value.is_null() { v.visit_none() } else { v.visit_some(self) }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &str, v: V) -> Result<V::Value, Self::Error> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        names: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Self::Error> {
        self.value.clone().deserialize_enum(name, names, v)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct
        seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// A half part that such a format has left out leaves nothing behind.
#[track_caller]
fn same_leniently<T: Both + Debug>(shape: &'static Shape, json: &[u8]) {
    let Ok(value) = serde_json::from_slice(json) else { return };
    for cut in [false, true] {
        let from = Lenient { value: &value, cut };
        let theirs = T::deserialize(from).map(|x| plain(&x)).ok();
        let _expected = expect::<0>(shape);
        let ours = Value::deserialize(from).ok();
        ours.iter().for_each(|x| in_a_list(shape, x));
        assert_eq!(ours.map(|x| plain(&x)), theirs, "cut: {cut}, {value}");
    }
}

// ---- the tests

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Line {
    name: String,
    count: u32,
    price: f64,
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Order {
    id: u64,
    note: Option<String>,
    paid: bool,
    lines: Vec<Line>,
    tags: BTreeMap<String, i32>,
}

fn order() -> &'static Shape {
    let mut s = Shapes::default();
    let [u32, u64, i32, f64, text, bool] = [U32, U64, I32, F64, STR, BOOL].map(|k| s.add(&[k]));
    let line = s.structure("Line", 0, &[("name", "", 0, text), ("count", "", 0, u32), ("price", "", 0, f64)]);
    let (lines, note, tags) = (s.add(&[16, line]), s.add(&[15, text]), s.add(&[17, text, i32]));
    let fields = [
        ("id", "", 0, u64),
        ("note", "", MAY_MISS | BY_NAME_ONLY, note),
        ("paid", "", 0, bool),
        ("lines", "", 0, lines),
        ("tags", "", 0, tags),
    ];
    let root = s.structure("Order", 0, &fields);
    s.finish(1, root)
}

fn an_order() -> Order {
    let line = |name: &str, count| Line { name: name.into(), count, price: 0.5 };
    Order {
        id: 7,
        note: Some("fäst \"x\"".into()),
        paid: true,
        lines: vec![line("nut", 3), line("", 0)],
        tags: [("a".into(), -1), ("b".into(), i32::MAX)].into(),
    }
}

#[test]
fn a_struct() {
    same(order(), &an_order());
    same(order(), &Order { note: Some(String::new()), lines: vec![], tags: BTreeMap::new(), ..an_order() });
}

#[test]
fn a_struct_from_damaged_input() {
    damaged::<Order>(order(), &serde_json::to_string(&an_order()).unwrap());
    noise(order(), &an_order());
}

#[test]
fn fields_in_any_order() {
    let json = br#"{"tags":{"k":1},"extra":[{"deep":null}],"lines":[{"price":1,"name":"n","count":2}],"paid":false,"id":1}"#;
    same_json::<Order>(order(), json);
    let value = read_blood(&FORMATS[0], order(), json).unwrap();
    let (words, text) = value.taken(order());
    assert_eq!(text, "kn");
    assert_eq!(words, [0, 1, 0, 1, 1, 1, 2, 1f64.to_bits(), 1, 0, 1, 1]);
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Numbers {
    a: i8,
    b: i64,
    c: f32,
    d: char,
    e: (u8, String),
    f: [u8; 3],
    g: Option<Option<u8>>,
    h: (),
}

#[test]
fn every_kind_of_value() {
    let mut s = Shapes::default();
    let [i8, i64, f32, char, u8, text, unit] = [I8, I64, F32, CHAR, U8, STR, 0].map(|k| s.add(&[k]));
    let (pair, array, some) = (s.add(&[18, 2, u8, text]), s.add(&[19, 3, u8]), s.add(&[15, u8]));
    let some = s.add(&[15, some]);
    let named =
        [("a", i8), ("b", i64), ("c", f32), ("d", char), ("e", pair), ("f", array), ("g", some), ("h", unit)];
    let fields =
        named.map(|(name, of)| (name, "", if name == "g" { MAY_MISS | BY_NAME_ONLY } else { 0 }, of));
    let root = s.structure("Numbers", 0, &fields);
    let shape = s.finish(2, root);
    let x = Numbers {
        a: -128,
        b: i64::MIN,
        c: 0.1,
        d: '\u{1F600}',
        e: (1, "é".into()),
        f: [1, 2, 3],
        g: Some(Some(4)),
        h: (),
    };
    same(shape, &x);
    noise(shape, &x);
    damaged::<Numbers>(shape, &serde_json::to_string(&x).unwrap());
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(alias = "user")]
    name: String,
    #[serde(default = "port")]
    port: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    roles: Vec<String>,
}

fn port() -> u16 {
    8080
}

#[test]
fn defaults_aliases_and_unknown_fields() {
    let mut s = Shapes::default();
    let (text, number) = (s.add(&[STR]), s.add(&[3]));
    let roles = s.add(&[16, text]);
    let fields = [("name", "user", 0, text), ("port", "", MAY_MISS, number), ("roles", "", MAY_MISS, roles)];
    let root = s.structure("Config", 1, &fields);
    let shape = s.finish(3, root);
    same(shape, &Config { name: "n".into(), port: 1, roles: vec!["r".into()] });
    let some = read_blood(&FORMATS[0], shape, br#"{"user":"n"}"#).unwrap();
    assert_eq!(serde_json::to_string(&some).unwrap(), r#"{"name":"n"}"#);
    // Blood fills the defaults in, so only what is refused can be compared.
    for json in [
        r#"{"user":"n","x":1}"#,
        r#"{"user":"n","name":"m"}"#,
        r#"{"port":1}"#,
        r#"[]"#,
        "3",
        r#"{"name":"n","port":70000}"#,
    ] {
        let theirs = serde_json::from_str::<Config>(json).unwrap_err().to_string();
        assert_eq!(read_blood(&FORMATS[0], shape, json.as_bytes()).unwrap_err(), theirs);
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Pin {
    label: String,
    #[serde(flatten)]
    at: Place,
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Place {
    x: i64,
    y: i64,
}

#[test]
fn a_flattened_struct() {
    let mut s = Shapes::default();
    let (text, number) = (s.add(&[STR]), s.add(&[I64]));
    let root = s.structure("Pin", 2, &[("label", "", 0, text), ("x", "", 0, number), ("y", "", 0, number)]);
    let shape = s.finish(4, root);
    same(shape, &Pin { label: "l".into(), at: Place { x: 1, y: -1 } });
}

/// All that no other field takes.
#[test]
fn a_struct_with_the_rest() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Rest {
        id: u64,
        #[serde(flatten)]
        rest: BTreeMap<String, u64>,
    }
    let mut s = Shapes::default();
    let [text, u64] = [STR, U64].map(|k| s.add(&[k]));
    let rest = s.add(&[17, text, u64]);
    let root = s.structure("Rest", 2, &[("id", "", 0, u64), ("", "", 4, rest)]);
    let shape = s.finish(18, root);
    same(shape, &Rest { id: 1, rest: [("a".into(), 2), ("b".into(), 3)].into() });
    damaged_but::<Rest>(shape, r#"{"a":1,"id":2,"x":3}"#, by_outcome);
}

#[test]
fn a_half_element_leaves_nothing() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Doc {
        parts: Vec<(String, u64, Option<Place>)>,
        rest: Vec<u64>,
    }
    let mut s = Shapes::default();
    let [text, u64, i64] = [STR, U64, I64].map(|k| s.add(&[k]));
    let place = s.structure("Place", 0, &[("x", "", 0, i64), ("y", "", 0, i64)]);
    let place = s.add(&[15, place]);
    let part = s.add(&[18, 3, text, u64, place]);
    let (parts, rest) = (s.add(&[16, part]), s.add(&[16, u64]));
    let root = s.structure("Doc", 0, &[("parts", "", 0, parts), ("rest", "", 0, rest)]);
    let shape = s.finish(19, root);
    for json in [
        r#"{"parts":[["a",2,null],["b","x",null]],"rest":[7,8]}"#,
        r#"{"parts":[["a",2,null],["b",2,{"x":9,"y":"no"}]],"rest":[7,8]}"#,
        r#"{"parts":[["a",2,null],["b",2,{"y":9,"x":1}]],"rest":[7,8]}"#,
    ] {
        same_json_but::<Doc>(shape, json.as_bytes(), |_, _| true);
    }
    damaged::<Doc>(shape, r#"{"parts":[["a",2,null],["b",2,{"x":9,"y":3}]],"rest":[7,8]}"#);
}

macro_rules! figure {
    ($name:ident, $(#[$about:meta])*) => {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        $(#[$about])*
        enum $name {
            Empty,
            At(Place),
            Box { w: u8, name: Option<String> },
            Sizes(BTreeMap<String, u64>),
        }

        impl $name {
            fn all() -> [$name; 5] {
                [
                    $name::Empty,
                    $name::At(Place { x: 1, y: 2 }),
                    $name::Box { w: 3, name: None },
                    $name::Box { w: 3, name: Some("n".into()) },
                    $name::Sizes([("k".into(), 9)].into()),
                ]
            }
        }
    };
}

figure!(External,);
figure!(Internal, #[serde(tag = "type")]);
figure!(Adjacent, #[serde(tag = "t", content = "c")]);
figure!(Untagged, #[serde(untagged)]);

fn figure(of: &str, id: u64, flags: u64, tags: [&str; 2]) -> &'static Shape {
    let mut s = Shapes::default();
    let [i64, u8, text, u64] = [I64, U8, STR, U64].map(|k| s.add(&[k]));
    let (place, name) =
        (s.structure("Place", 0, &[("x", "", 0, i64), ("y", "", 0, i64)]), s.add(&[15, text]));
    let sizes = s.add(&[17, text, u64]);
    let variants: [(&str, u64, u64, &[Field]); 4] = [
        ("Empty", 0, 0, &[]),
        ("At", 1, 0, &[("0", "", 0, place)]),
        ("Box", 3, 0, &[("w", "", 0, u8), ("name", "", MAY_MISS | BY_NAME_ONLY, name)]),
        ("Sizes", 1, 0, &[("0", "", 0, sizes)]),
    ];
    let root = s.variants(of, flags, tags, &variants);
    s.finish(id, root)
}

#[test]
fn an_enum() {
    let shape = figure("External", 10, 0, ["", ""]);
    for x in External::all() {
        // TOML has no enum at the top.
        same(shape, &x);
        noise(shape, &x);
        damaged::<External>(shape, &serde_json::to_string(&x).unwrap());
    }
}

#[test]
fn an_enum_with_an_internal_tag() {
    let shape = figure("Internal", 11, 0, ["type", ""]);
    for x in Internal::all() {
        same(shape, &x);
        damaged_but::<Internal>(shape, &serde_json::to_string(&x).unwrap(), by_outcome);
    }
    for json in [
        r#"{"x":1,"y":2,"type":"At"}"#,
        r#"{"k":5,"type":"Sizes"}"#,
        r#"{"w":1,"type":"Box","name":"n"}"#,
        r#"{"type":"At","x":1,"type":"At","y":2}"#,
    ] {
        same_json_but::<Internal>(shape, json.as_bytes(), |ours, theirs| ours.starts_with(theirs));
    }
}

/// Beside the tag of a variant without fields, serde does not care what there is, and a key can be anything.
#[test]
fn keys_that_are_no_text() {
    let shape = figure("Internal", 71, 0, ["type", ""]);
    let [map, tag, name, seven]: [&[u8]; 4] = [b"\x82", b"\xa4type", b"\xa5Empty", b"\x91\x07"];
    let msgpack = &FORMATS[3];
    // A list, a map, nothing, a number, and a text; and the tag once more.
    for (key, is_good) in [
        (&b"\x91\x01"[..], true),
        (b"\x81\x01\x02", true),
        (b"\xc0", true),
        (b"\x05", true),
        (b"\xa1k", true),
        (tag, false),
    ] {
        let after = [map, tag, name, key, seven].concat();
        let before = [map, key, seven, tag, name].concat();
        for bytes in [after, before] {
            let theirs = read::<Internal>(msgpack, &bytes);
            let ours = read_blood(msgpack, shape, &bytes);
            assert_eq!(theirs.is_ok(), is_good, "{key:x?}: {theirs:?}");
            assert_eq!(ours.map(|x| plain(&x)).ok(), theirs.map(|x| plain(&x)).ok(), "{bytes:x?}");
        }
    }
}

#[test]
fn an_enum_with_an_adjacent_tag() {
    let shape = figure("Adjacent", 12, 0, ["t", "c"]);
    for x in Adjacent::all() {
        same(shape, &x);
        damaged_but::<Adjacent>(shape, &serde_json::to_string(&x).unwrap(), by_outcome);
    }
    for json in [r#"{"c":{"x":1,"y":2},"t":"At"}"#, r#"{"c":1,"t":"At"}"#, r#"{"t":"At"}"#, r#"{"c":{}}"#] {
        same_json_but::<Adjacent>(shape, json.as_bytes(), |ours, theirs| ours.starts_with(theirs));
    }
}

#[test]
fn an_enum_without_a_tag() {
    let shape = figure("Untagged", 13, 4, ["", ""]);
    for x in Untagged::all() {
        same(shape, &x);
        damaged::<Untagged>(shape, &serde_json::to_string(&x).unwrap());
    }
}

#[test]
fn a_variant_with_positions() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    enum Move {
        To(i32, i32),
    }
    let mut s = Shapes::default();
    let i32 = s.add(&[I32]);
    let root = s.variants("Move", 0, ["", ""], &[("To", 2, 0, &[("0", "", 0, i32), ("1", "", 0, i32)])]);
    let shape = s.finish(14, root);
    same(shape, &vec![Move::To(1, -1)][0]);
    damaged::<Move>(shape, r#"{"To":[1,-1]}"#);
}

#[test]
fn a_type_that_holds_itself_and_deep_input() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Tree(Vec<Tree>);
    let mut s = Shapes::default();
    // The transparent struct 0 is the list 1 of 0.
    s.add(&[22, 0, 0, 1]);
    s.add(&[16, 0]);
    let shape = s.finish(15, 0);
    same_json::<Tree>(shape, b"[[],[[]]]");
    let deep = "[".repeat(100_000);
    same_json::<Tree>(shape, deep.as_bytes());
    // Without a limit of its own, the format would let this overflow the stack.
    let deep: Vec<u8> = [0x91].repeat(1_000_000);
    assert!(read_blood(&FORMATS[3], shape, &deep).unwrap_err().contains("recursion limit exceeded"));
}

#[test]
fn any_value() {
    let mut s = Shapes::default();
    let any = s.add(&[23]);
    let shape = s.finish(40, any);
    let json = r#"{"a":[null,true,-1,18446744073709551615,0.5,"é"],"b":{"":{}},"c":[]}"#;
    same_json::<serde_json::Value>(shape, json.as_bytes());
    damaged::<serde_json::Value>(shape, json);
    noise(shape, &serde_json::from_str::<serde_json::Value>(json).unwrap());
    same_json::<serde_json::Value>(shape, "[".repeat(10_000).as_bytes());
    // Beside fields of its own.
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Event {
        id: u64,
        data: serde_json::Value,
        more: Option<serde_json::Value>,
    }
    let mut s = Shapes::default();
    let (any, u64) = (s.add(&[23]), s.add(&[U64]));
    let some = s.add(&[15, any]);
    let fields = [("id", "", 0, u64), ("data", "", 0, any), ("more", "", MAY_MISS | BY_NAME_ONLY, some)];
    let root = s.structure("Event", 0, &fields);
    let shape = s.finish(41, root);
    damaged::<Event>(shape, r#"{"id":1,"data":{"x":[1]},"more":null}"#);
    same_json::<Event>(shape, br#"{"id":1,"data":null,"more":{"a":{}}}"#);
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    #[serde(tag = "t")]
    enum Tagged {
        Of(serde_json::Value),
    }
    let mut s = Shapes::default();
    let any = s.add(&[23]);
    let root = s.variants("Tagged", 0, ["t", ""], &[("Of", 1, 0, &[("0", "", 0, any)])]);
    let shape = s.finish(42, root);
    same_json::<Tagged>(shape, br#"{"t":"Of","x":1}"#);
}

#[test]
fn a_list_of_nothing() {
    let mut s = Shapes::default();
    s.add(&[0]);
    s.add(&[16, 0]);
    let shape = s.finish(16, 1);
    // `postcard` believes the length: 2^63 elements in ten bytes.
    let bytes = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
    assert!(read_blood(&FORMATS[6], shape, &bytes).is_err());
    let few = read_blood(&FORMATS[6], shape, &[3]).unwrap();
    in_a_list(shape, &few);
    assert_eq!(few.taken(shape), (vec![3], String::new()));
}

#[test]
fn rows_and_pairs() {
    let mut s = Shapes::default();
    let [u32, f64, text] = [U32, F64, STR].map(|k| s.add(&[k]));
    let root = s.structure("Line", 0, &[("name", "", 0, text), ("count", "", 0, u32), ("price", "", 0, f64)]);
    let shape = s.finish(17, root);
    let _expected = expect::<0>(shape);
    let rows = "price,name,count\n0.5,nut,3\n1.5,\"a,b\",4\n";
    let theirs: Vec<Line> =
        csv::Reader::from_reader(rows.as_bytes()).deserialize().map(Result::unwrap).collect();
    let ours: Vec<Value> =
        csv::Reader::from_reader(rows.as_bytes()).deserialize().map(Result::unwrap).collect();
    fn table<T: Serialize>(all: &[T]) -> String {
        let mut to = csv::Writer::from_writer(Vec::new());
        all.iter().for_each(|x| to.serialize(x).unwrap());
        String::from_utf8(to.into_inner().unwrap()).unwrap()
    }
    assert_eq!(table(&ours), table(&theirs));
    let pairs = serde_urlencoded::to_string(&theirs[1]).unwrap();
    let ours: Value = serde_urlencoded::from_str(&pairs).unwrap();
    assert_eq!(serde_urlencoded::to_string(&ours).unwrap(), pairs);
}

#[test]
fn the_expected_type_is_that_of_the_innermost_call() {
    let of = |id, kind| {
        let mut s = Shapes::default();
        s.add(&[kind]);
        s.finish(id, 0)
    };
    let (text, number) = (of(20, STR), of(21, U8));
    let get = |json| serde_json::from_str::<Value>(json);
    let _outer = expect::<0>(text);
    {
        let _inner = expect::<0>(number);
        assert_eq!(get("3").unwrap().taken(number).0, [3]);
    }
    assert_eq!(get("\"a\"").unwrap().taken(text).1, "a");
    let elsewhere = std::thread::spawn(|| serde_json::from_str::<Value>("3").unwrap_err().to_string());
    assert!(elsewhere.join().unwrap().contains("another thread"));
}

/// `cargo test --release -p formats -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn speed() {
    let line = |i: u32| Line { name: format!("article {i}"), count: i, price: f64::from(i) / 8.0 };
    let orders: Vec<Order> = (0..4500)
        .map(|i| Order { id: i, lines: (0..3).map(|k| line(i as u32 * 3 + k)).collect(), ..an_order() })
        .collect();
    let mut s = Shapes::default();
    let [u32, u64, i32, f64, text, bool] = [U32, U64, I32, F64, STR, BOOL].map(|k| s.add(&[k]));
    let line = s.structure("Line", 0, &[("name", "", 0, text), ("count", "", 0, u32), ("price", "", 0, f64)]);
    let (lines, note, tags) = (s.add(&[16, line]), s.add(&[15, text]), s.add(&[17, text, i32]));
    let fields = [
        ("id", "", 0, u64),
        ("note", "", 3, note),
        ("paid", "", 0, bool),
        ("lines", "", 0, lines),
        ("tags", "", 0, tags),
    ];
    let order = s.structure("Order", 0, &fields);
    let root = s.add(&[16, order]);
    let shape = s.finish(30, root);
    let _expected = expect::<0>(shape);
    /// The best of many runs of each. They take turns, so that both see the same load.
    fn best<T, U>(mut a: impl FnMut() -> T, mut b: impl FnMut() -> U) -> (f64, f64) {
        fn time<T>(run: &mut impl FnMut() -> T) -> f64 {
            let start = std::time::Instant::now();
            std::hint::black_box(run());
            start.elapsed().as_secs_f64() * 1e3
        }
        (0..400).fold((f64::MAX, f64::MAX), |least, _| (least.0.min(time(&mut a)), least.1.min(time(&mut b))))
    }
    for format in FORMATS.iter().filter(|f| f.name != "yaml" && f.name != "toml" && f.name != "pretty json") {
        let bytes = write(format, &orders).unwrap();
        let ours: Value = read(format, &bytes).unwrap();
        let writing = best(|| write(format, &orders), || write(format, &ours));
        let reading = best(|| read::<Vec<Order>>(format, &bytes), || read::<Value>(format, &bytes));
        println!(
            "{:14} {:7} bytes: write {:.2} ms, derive {:.2}; read {:.2} ms, derive {:.2}",
            format.name,
            bytes.len(),
            writing.1,
            writing.0,
            reading.1,
            reading.0
        );
    }
}

#[derive(Serialize, Deserialize)]
enum Tree {
    Leaf(i64),
    Fork(Box<Tree>, Box<Tree>),
}

fn tree() -> &'static Shape {
    let mut s = Shapes::default();
    let number = s.add(&[9]);
    let itself = number + 1;
    let fork = [("0", "", 0, itself), ("1", "", 0, itself)];
    let root =
        s.variants("Tree", 0, ["", ""], &[("Leaf", 1, 0, &[("0", "", 0, number)]), ("Fork", 2, 0, &fork)]);
    assert_eq!(root, itself);
    s.finish(43, root)
}

/// The stack that the deepest value takes, for each format: a process of its own for each try.
#[test]
#[ignore = "a measurement"]
fn stack_need() {
    if let Ok(job) = std::env::var("STACK_NEED") {
        let (format, kib) = job.split_once(' ').unwrap();
        let (format, kib): (usize, usize) = (format.parse().unwrap(), kib.parse().unwrap());
        let shape = tree();
        let mut value = Tree::Leaf(1);
        for _ in 0..55 {
            value = Tree::Fork(Box::new(value), Box::new(Tree::Leaf(0)));
        }
        let bytes = write(&FORMATS[format], &value).unwrap();
        let run = move || match read_blood(&FORMATS[format], shape, &bytes) {
            Ok(value) => println!("read, written: {:?}", write(&FORMATS[format], &value).map(|_| ())),
            Err(e) => println!("{e}"),
        };
        std::thread::Builder::new().stack_size(kib * 1024).spawn(run).unwrap().join().unwrap();
        return;
    }
    for format in 0..FORMATS.len() {
        for kib in [16, 32, 48, 64, 96, 128, 192, 256, 384, 512, 1024, 2048] {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["stack_need", "--ignored", "--exact", "--nocapture"])
                .env("STACK_NEED", format!("{format} {kib}"))
                .output()
                .unwrap();
            if out.status.success() {
                let said = String::from_utf8_lossy(&out.stdout).into_owned();
                let line = said
                    .lines()
                    .find(|l| !l.is_empty() && !l.starts_with("running"))
                    .unwrap_or("")
                    .to_string();
                println!("{}: {kib} KiB: {line}", FORMATS[format].name);
                break;
            }
        }
    }
}
