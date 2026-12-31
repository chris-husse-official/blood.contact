//! Functions for any type that serde can write or read.

mod common;

use common::json::Json;
use common::*;
use std::process::Command;

/// What the first run of the compiler asks about serde.
const STUB: &str = "pub trait Serialize { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error>; }
    pub trait Serializer: Sized { type Ok; type Error; }
    pub trait Deserialize<'de>: Sized { fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error>; }
    pub trait Deserializer<'de>: Sized { type Error; }
    pub trait DeserializeOwned: for<'de> Deserialize<'de> {}
    impl<T: for<'de> Deserialize<'de>> DeserializeOwned for T {}
    impl<T: Serialize> Serialize for Vec<T> {
        fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> { loop {} }
    }";

/// The directory of a stub of serde, and the option that makes it a dependency.
fn with_stub() -> (FreshDir, String) {
    let dir = fresh_dir("serde");
    std::fs::write(dir.join("serde.rs"), STUB).unwrap();
    let stub = Command::new(BLOOD_RUSTC)
        .args(["rustc", "--edition=2024", "--crate-type=rlib", "--crate-name=serde", "--out-dir"])
        .args([&*dir, &dir.join("serde.rs")])
        .output()
        .unwrap();
    assert!(stub.status.success(), "{}", stderr(&stub));
    let library = format!("serde={}", dir.join("libserde.rlib").display());
    (dir, library)
}

fn refused(source: &str, want: &[&str]) {
    let (dir, library) = with_stub();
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
        "#[blood::visible] pub fn f<T: Serialize + Default, U>(_x: T, _y: U) {}",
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

const CACHE: &str = "pub struct Cached<T> { all: Vec<T> }
    impl<T> Cached<T> { pub fn first(&self) -> Option<&T> { self.all.first() } }
    impl<T: Serialize> Cached<T> { pub fn save(&self) -> String { String::new() } }
    impl<T: DeserializeOwned> Cached<T> { pub fn load(_text: &str) -> Cached<T> { Cached { all: Vec::new() } } }";

/// A generic type of Rust that holds values of Blood, and writes and reads them itself.
#[test]
fn a_type_that_is_written_and_read() {
    let view = read_view(&built("formats").join("out"));
    let cache = view["types"].find("name", "Cache");
    assert_eq!(
        cache["elements"],
        Json::parse(r#"[{"name": "T", "needs": ["read", "write"], "exact": true}]"#)
    );
    let find = |name: &str| view["functions"].find("name", name).clone();
    assert_eq!(find("save_elsewhere")["elements"], cache["elements"]);
    let larger = Json::parse(r#"[{"name": "T", "needs": ["eq", "ord", "write"], "exact": true}]"#);
    assert_eq!(find("larger_as_json")["elements"], larger);
}

#[test]
fn a_type_has_to_ask_for_serde() {
    let cache = format!("{CACHE} #[blood::expose] pub type Cache<T> = Cached<T>;");
    for (function, bound) in [
        ("f<T: Serialize>(_x: &Cache<T>)", "Serialize"),
        ("f<T: DeserializeOwned>(_text: &str) -> Cache<T>", "DeserializeOwned"),
    ] {
        let source = format!("{cache} #[blood::visible] pub fn {function} {{ loop {{}} }}");
        refused(&source, &["`f` cannot be exposed", &format!("pub type Cache<T: {bound}>")]);
    }
}

/// A type that does not name `T` could keep what makes one, for another type of Blood than the one that is read next.
#[test]
fn what_could_hide_a_reader() {
    let cache =
        format!("{CACHE} #[blood::expose] pub type Cache<T: Serialize + DeserializeOwned> = Cached<T>;");
    for (kept, by) in [("Box<dyn Fn(&str) + 'a>", "dyn"), ("fn(&'a str) -> bool", "fn(")] {
        let source = format!(
            "{cache} #[blood::visible] pub struct Loader<'a> {{ _load: Vec<Option<{kept}>> }}
             #[blood::visible] pub fn f<'a, T: Serialize + DeserializeOwned>(_x: &'a Cache<T>) -> Loader<'a> {{ loop {{}} }}"
        );
        refused(&source, &["`f` cannot be exposed", "Loader<'a>", by, "give the result a type of its own"]);
    }
    // What lives forever can be about a `T` that does, too.
    let kept = "#[blood::visible] pub struct Loader { _load: Vec<Box<dyn Fn(&str)>> }";
    let f = "#[blood::visible] pub fn f<T: Serialize + DeserializeOwned";
    let source = format!("{cache} {kept} {f} + 'static>(_x: &Cache<T>) -> Loader {{ loop {{}} }}");
    refused(&source, &["`f` cannot be exposed", "`Loader`", "dyn", "give the result a type of its own"]);
    let forever = "pub struct Forever<T: 'static>(Vec<T>);
        #[blood::expose] pub type Kept<T: Serialize + DeserializeOwned> = Forever<T>;";
    let source = format!("{forever} {kept} {f}>(_x: &Kept<T>) -> Loader {{ loop {{}} }}");
    refused(&source, &["`f` cannot be exposed", "`Loader`", "dyn", "give the result a type of its own"]);
    // One of another `T` cannot.
    let (dir, library) = with_stub();
    let source = format!("use serde::*; {cache} {kept} {f}>(_x: &Cache<T>) -> Loader {{ loop {{}} }}");
    let out = compile(&dir, "good", &["--extern", &library], &source);
    assert!(!stderr(&out).contains("cannot be exposed"), "{}", stderr(&out));
}

/// A closure that Rust keeps could get such a value when another function says for which type one is made.
#[test]
fn closures_that_get_what_serde_makes() {
    let cache = format!("{CACHE} #[blood::expose] pub type Cache<T: DeserializeOwned> = Cached<T>;");
    let f = |g: &str| {
        format!(
            "{cache} #[blood::visible] pub fn f<T: DeserializeOwned + 'static>(_x: &Cache<T>, g: {g}) {{}}"
        )
    };
    refused(
        &f("Box<dyn Fn(T)>"),
        &["`f` cannot be exposed", "the closure `g`", "Write a function for one type"],
    );
    refused(&f("impl Fn(&T) + 'static"), &["`f` cannot be exposed", "the closure `g`"]);
    let (dir, library) = with_stub();
    for good in ["impl Fn(T)", "impl Fn(u8) -> T + 'static"] {
        let out = compile(&dir, "good", &["--extern", &library], &format!("use serde::*; {}", f(good)));
        assert!(!stderr(&out).contains("cannot be exposed"), "{good}\n{}", stderr(&out));
    }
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

/// Rust has only a view of the value, for as long as the call takes.
#[test]
fn a_closure_that_holds_a_value() {
    let step = "#[blood::expose] pub type Step = Box<dyn Fn(u64) -> u64>;";
    let holds =
        "pub fn f<T: Serialize + 'static>(t: T) -> impl Fn(u64) -> u64 { move |x| { let _ = &t; x } }";
    refused(&format!("{step} #[blood::visible] {holds}"), &["`f`", "holds values of `T`"]);
}
