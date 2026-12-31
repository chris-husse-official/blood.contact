//! Functions for any type that serde can write or read.

mod common;

use common::json::Json;
use common::*;
use std::process::Command;

/// What the first run of the compiler asks about serde.
const STUB: &str = "pub trait Serialize {} pub trait Deserialize<'de>: Sized {}
    pub trait DeserializeOwned: for<'de> Deserialize<'de> {}
    impl<T: for<'de> Deserialize<'de>> DeserializeOwned for T {}";

fn refused(source: &str, want: &[&str]) {
    let dir = fresh_dir("serde");
    std::fs::write(dir.join("serde.rs"), STUB).unwrap();
    let stub = Command::new(BLOOD_RUSTC)
        .args(["rustc", "--edition=2024", "--crate-type=rlib", "--crate-name=serde", "--out-dir"])
        .args([&*dir, &dir.join("serde.rs")])
        .output()
        .unwrap();
    assert!(stub.status.success(), "{}", stderr(&stub));
    let library = format!("serde={}", dir.join("libserde.rlib").display());
    let source = format!("use serde::*; {source}");
    let out = compile(&dir, "bad", &["--extern", &library], &source);
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

#[test]
fn functions_of_other_crates_and_of_this_one() {
    let dir = built("formats");
    let view = read_view(&dir.join("out"));
    let find = |name: &str| view["functions"].find("name", name).clone();
    let value = Json::parse(r#"{"kind": "value", "of": 0}"#);

    let write = find("to_json");
    assert_eq!(write["generics"], Json::parse(r#"[{"name": "T", "write": true, "read": false}]"#));
    assert_eq!(
        write["params"].list()[0]["type"],
        Json::parse(r#"{"kind": "ref", "mut": false, "to": {"kind": "value", "of": 0}}"#)
    );
    assert_eq!(write["result"], Json::parse(r#"{"kind": "string"}"#));
    assert_eq!(write["error"], Json::parse(r#"{"kind": "named", "name": "Error"}"#));

    let read = find("from_json");
    assert_eq!(read["generics"], Json::parse(r#"[{"name": "T", "write": false, "read": true}]"#));
    assert_eq!(read["result"], value);
    assert_eq!(read["borrows"], Json::Null);

    let both = find("convert");
    assert_eq!(both["generics"].list().len(), 2);
    assert_eq!(both["params"].list()[0]["type"], value);
    assert_eq!(both["result"], Json::parse(r#"{"kind": "value", "of": 1}"#));

    // Without a type parameter, a function has no such key.
    assert!(view["functions"].list().iter().all(|f| f["name"].str() != "none"));
    assert_eq!(view["values"]["shape"].str(), "__blood_formats__0shape");
    assert_eq!(view["values"]["describe"].str(), "__blood_formats__0describe");
}

#[test]
fn what_a_blood_value_has_not() {
    refused(
        "#[blood::visible] pub fn f<T: Serialize + Default>() -> T { T::default() }",
        &["`f` cannot be exposed", "`T` needs `Default`", "a Blood value has only what serde needs"],
    );
    refused(
        "#[blood::visible] pub fn f<T: Serialize + Iterator<Item = u8>>(_x: T) {}",
        &["`T` needs `Iterator`"],
    );
    refused(
        "#[blood::visible] pub fn f<T: Serialize, U>(_x: T, _y: U) {}",
        &["`U` has neither `Serialize` nor `Deserialize`"],
    );
    refused(
        "#[blood::visible] pub fn f<const N: usize, T: Serialize>(_x: T) {}",
        &["generic: expose a free function that picks the types"],
    );
}

const HOLDS: &str = "holds a `T`: a value of Blood's own stands alone";

#[test]
fn where_a_blood_value_cannot_stand() {
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(_x: &mut T) {}",
        &["`_x` has the type `&mut T`", "would change a copy"],
    );
    refused("#[blood::visible] pub fn f<T: Serialize>(_x: &mut [T]) {}", &["would change a copy"]);
    refused("#[blood::visible] pub fn f<T: Serialize>(x: &[T]) -> &[T] { x }", &["is a borrow of a copy"]);
    refused("#[blood::visible] pub fn f<T: Serialize>(_x: Vec<Option<T>>) {}", &["`_x` has the type", HOLDS]);
    refused("#[blood::visible] pub fn f<T: Serialize>(_x: Option<T>) {}", &["`_x` has the type", HOLDS]);
    refused(
        "#[blood::visible] pub fn f<T: DeserializeOwned>() -> Vec<Vec<T>> { todo!() }",
        &["the result `Vec<Vec<T>>`", HOLDS],
    );
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(x: &T) -> &T { x }",
        &["the result `&T`", "is a borrow of a copy"],
    );
    refused(
        "#[blood::visible] pub fn f<T: DeserializeOwned + 'static>() -> &'static (T, u8) { loop {} }",
        &["the result `&'static (T, u8)`", "is a borrow of a copy"],
    );
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(_x: (T, u8)) {}",
        &["`_x` has the type `(T, u8)`", HOLDS],
    );
}

#[test]
fn a_function_is_exposed_once() {
    refused(
        "#[blood::expose(methods = [a])] pub use std::mem::size_of_val;",
        &["`size_of_val` is a function, which has no methods"],
    );
    refused(
        "#[blood::visible] pub fn f() {} pub mod m { pub fn g() {} } #[blood::expose] pub use m::g;",
        &["`g` is a function of this crate: mark its definition `#[blood::visible]`"],
    );
}

/// A closure can stand beside a value of any type, but cannot be about one.
#[test]
fn closures_and_values() {
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(x: &T, g: impl Fn(T)) {}",
        &["the closure `g` has `T` in its type", "the caller chooses"],
    );
    refused(
        "#[blood::visible] pub fn f<T: DeserializeOwned>(g: impl Fn(&str) -> Option<T>) -> u8 { 0 }",
        &["the closure `g` has `Option<T>` in its type", "the caller chooses"],
    );
    // This one has only the fault that is asked for, so the closure beside the value is none.
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(x: &T, g: impl Fn(u8)) {}
         #[blood::visible] pub fn h(x: i128) {}",
        &["`h` cannot be exposed"],
    );
}
