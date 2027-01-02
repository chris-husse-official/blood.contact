//! Functions for any type that serde can write or read.

mod common;

use common::json::Json;
use common::*;
use std::path::Path;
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

/// With the real serde, which the wrappers of what crosses are made of.
fn view(source: &str) -> Json {
    let dir = fresh_dir("values");
    let source = format!("use serde::{{Serialize, de::DeserializeOwned}};\n{source}");
    let krate = write_crate(&dir, "values", "serde = { version = \"1.0.228\", features = [\"derive\"] }", &[("src/lib.rs", &source)]);
    with_known_versions(&krate);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).env("CARGO_NET_OFFLINE", "true").output().unwrap();
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    read_view(&dir.join("out"))
}

/// The versions of the conformance crates, so that nothing has to be fetched.
fn with_known_versions(krate: &Path) {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../conformance/Cargo.lock");
    std::fs::copy(lock, krate.join("Cargo.lock")).unwrap();
}

/// What `T` of the function `name` needs.
fn needs(view: &Json, name: &str) -> Json {
    view["functions"].find("name", name)["elements"].find("name", "T")["needs"].clone()
}

/// With more in its bounds, or inside of something, a value is one that Rust holds and asks Blood about, as in a container.
#[test]
fn values_with_more_than_serde() {
    let view = view(
        "#[blood::visible] pub fn made<T: Serialize + Default>() -> T { T::default() }
         #[blood::visible] pub fn said<T: Serialize + std::fmt::Display>(x: &T) -> String { x.to_string() }
         #[blood::visible] pub fn changed<T: Serialize>(x: &mut [T]) { x.reverse() }
         #[blood::visible] pub fn options<T: Serialize>(x: Vec<Option<T>>) -> usize { x.len() }
         #[blood::visible] pub fn rows<T: DeserializeOwned>() -> Vec<Vec<T>> { Vec::new() }
         #[blood::visible] pub fn pair<T: Serialize>(x: (T, u8)) -> u8 { x.1 }
         #[blood::visible] pub fn plain<T: Serialize + Clone + std::fmt::Debug>(x: &T, _: Vec<T>) -> Option<(u8, T)> { Some((1, x.clone())) }",
    );
    let all = |names: &str| Json::parse(names);
    assert_eq!(needs(&view, "made"), all(r#"["default", "write"]"#));
    assert_eq!(needs(&view, "said"), all(r#"["show", "write"]"#));
    for name in ["changed", "options", "pair"] {
        assert_eq!(needs(&view, name), all(r#"["write"]"#), "{name}");
    }
    assert_eq!(needs(&view, "rows"), all(r#"["read"]"#));
    // The faster way, for as long as it is enough.
    assert_eq!(view["functions"].find("name", "plain")["generics"].list().len(), 1);
}

/// A type of Rust has serde by itself. The mark says for which there is a function.
#[test]
fn types_of_rust_for_serde() {
    let view = view(
        "pub struct Form<F>(pub String, F);
         impl<F> Form<F> {
             pub fn add<T: Serialize>(&mut self, _: &T) {}
             pub fn read<T: DeserializeOwned>(&self) -> T { loop {} }
         }
         #[blood::visible] #[derive(Serialize, serde::Deserialize)] pub struct Key(u32);
         #[blood::expose(with = [add(T = _), add(T = Key), read(T = Key)])] pub type Page = Form<u8>;",
    );
    let of = |name: &str| view["functions"].find("name", name).clone();
    let key = r#"{"kind": "named", "name": "Key"}"#;
    assert_eq!(of("add")["generics"].list().len(), 1);
    let lent = format!(r#"{{"kind": "ref", "mut": false, "to": {key}}}"#);
    assert_eq!(of("add_key")["params"].list()[1]["type"], Json::parse(&lent));
    assert_eq!(of("read")["result"], Json::parse(key));
}

#[test]
fn what_a_blood_value_has_not() {
    refused(
        "#[blood::visible] pub fn f<T: Serialize + Iterator<Item = u8>>(_x: T) {}",
        &["`T` needs `Iterator`"],
    );
    refused(
        "#[blood::visible] pub fn f<T: Serialize + Iterator, U>(_x: T, _y: U) {}",
        &["`U` has neither `Serialize` nor `Deserialize`"],
    );
    refused(
        "#[blood::visible] pub fn f<const N: usize, T: Serialize>(_x: T) {}",
        &["generic: expose a free function that picks the types"],
    );
}

#[test]
fn where_a_blood_value_cannot_stand() {
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(_x: &mut (T, u8)) {}",
        &["`_x` has the type `&mut (T, u8)`", "would change a copy"],
    );
    refused("#[blood::visible] pub fn f<T: Serialize>(x: &mut T) -> &mut T { x }", &["`f`", "borrows from `x`"]);
    refused("#[blood::visible] pub fn f<T: Serialize>(x: &mut [T]) -> &mut [T] { x }", &["whose values Rust only has during the call"]);
    refused("#[blood::visible] pub fn f<T: Serialize>(x: Option<&T>) -> Option<&T> { x }", &["`f` cannot be exposed", "borrows from `x`"]);
    refused(
        "#[blood::visible] pub fn f<T: DeserializeOwned + 'static>() -> &'static (T, u8) { loop {} }",
        &["the result `&'static (T, u8)`"],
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
        Json::parse(r#"[{"name": "T", "needs": ["read", "write"], "made": true, "exact": true}]"#)
    );
    let find = |name: &str| view["functions"].find("name", name).clone();
    assert_eq!(find("save_elsewhere")["elements"], cache["elements"]);
    let larger = Json::parse(r#"[{"name": "T", "needs": ["eq", "partial_ord", "write"], "exact": true}]"#);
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

/// A reader that Rust keeps would read a value of the type that some other call is about. With the real serde, whose code
/// is what a reader is made of. Each `keep` has the shape of one that did so.
#[test]
fn readers_that_are_kept() {
    let source = r#"
        #![forbid(unsafe_code)]
        use serde::{Deserialize, Serialize, de::DeserializeOwned};
        use std::sync::{Arc, Mutex};
        type Reader = Box<dyn Fn(&str) -> bool + Send + Sync>;
        static READERS: Mutex<Vec<Reader>> = Mutex::new(Vec::new());
        fn is<T: DeserializeOwned + PartialEq>(like: &T, s: &str) -> bool { serde_json::from_str::<T>(s).is_ok_and(|x| x == *like) }

        #[blood::visible] pub fn keep_static<T: DeserializeOwned + PartialEq + Send + Sync + 'static>(like: T) {
            READERS.lock().unwrap().push(Box::new(move |s| is(&like, s)));
        }
        pub trait Event: DeserializeOwned + PartialEq + Send + Sync + 'static {}
        impl<T: DeserializeOwned + PartialEq + Send + Sync + 'static> Event for T {}
        #[blood::visible] pub struct Bus(Vec<Reader>);
        impl Bus {
            pub fn new() -> Bus { Bus(Vec::new()) }
            pub fn keep_bus<T: Event>(&mut self, like: T) { self.0.push(Box::new(move |s| is(&like, s))) }
        }
        #[blood::expose] pub type Check = Box<dyn Fn(&str) -> bool + Send + Sync>;
        #[blood::visible] pub fn keep_result<T: Event>(like: T) -> Check { Box::new(move |s| is(&like, s)) }
        pub struct Events<T>(Arc<Mutex<Vec<T>>>);
        #[blood::expose] pub type Inbox<T: DeserializeOwned> = Events<T>;
        #[blood::visible] pub fn keep_inbox<T: DeserializeOwned + Send + 'static>() -> Inbox<T> {
            let all = Arc::new(Mutex::new(Vec::new()));
            let to = all.clone();
            READERS.lock().unwrap().push(Box::new(move |s| serde_json::from_str::<T>(s).map(|x| to.lock().unwrap().push(x)).is_ok()));
            Events(all)
        }
        // The route on which a value is no more than serde sees of it.
        #[blood::visible] pub fn keep_form<T: DeserializeOwned + Serialize + 'static>() {
            READERS.lock().unwrap().push(Box::new(|s| serde_json::from_str::<T>(s).is_ok_and(|x| serde_json::to_string(&x).is_ok())));
        }
        // In code of this crate, which reads the type as a part of another one.
        #[derive(Deserialize)] struct Envelope<T> { body: T }
        #[blood::visible] pub fn keep_part<T: DeserializeOwned + 'static>() -> bool {
            let read: fn(&str) -> bool = |s| serde_json::from_str::<Envelope<T>>(s).is_ok_and(|x| { let _ = x.body; true });
            READERS.lock().unwrap().push(Box::new(read));
            true
        }

        #[blood::visible] pub fn fine<T: DeserializeOwned + PartialEq + Send + 'static>(like: T, s: &str) -> bool {
            READERS.lock().unwrap().iter().any(|f| f(s)) || is(&like, s)
        }
        #[blood::visible] pub fn fine_part<T: DeserializeOwned>(s: &str) -> Result<T, String> {
            serde_json::from_str::<Envelope<T>>(s).map(|x| x.body).map_err(|e| e.to_string())
        }
        #[blood::visible] pub fn fine_in_std<T: DeserializeOwned + Serialize>(s: &str) -> Result<Vec<T>, String> {
            let all = std::sync::OnceLock::new();
            all.get_or_init(|| s.lines().map(serde_json::from_str).collect::<Result<Vec<T>, _>>());
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| all.into_inner().unwrap())).unwrap().map_err(|e| e.to_string())
        }"#;
    let dir = fresh_dir("keeps");
    let dependencies = "serde = { version = \"1.0.228\", features = [\"derive\"] }\nserde_json = \"1.0.145\"";
    let krate = write_crate(&dir, "keeps", dependencies, &[("src/lib.rs", source)]);
    with_known_versions(&krate);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
        .output()
        .unwrap();
    let said = stderr(&out);
    assert!(!out.status.success(), "accepted: {said}");
    let kept = |name: &str| {
        said.contains(&format!("{name}` takes the address of code that makes values of a type parameter"))
    };
    for name in ["keep_static", "Bus::keep_bus", "keep_result", "keep_inbox", "keep_form", "keep_part"] {
        assert!(kept(name), "nothing about `{name}`: {said}");
    }
    assert!(!said.contains("fine"), "{said}");
}

/// A signature says nothing about what a function keeps, so it is no reason to refuse one.
#[test]
fn signatures_that_could_hide_a_reader() {
    let cache =
        format!("{CACHE} #[blood::expose] pub type Cache<T: Serialize + DeserializeOwned> = Cached<T>;");
    for kept in ["Box<dyn Fn(&str) + 'a>", "fn(&'a str) -> bool"] {
        let source = format!(
            "use serde::*; {cache} #[blood::visible] pub struct Loader<'a> {{ _load: Vec<Option<{kept}>> }}
             #[blood::visible] pub fn f<'a, T: Serialize + DeserializeOwned + 'static>(_x: &'a Cache<T>) -> Loader<'a> {{ loop {{}} }}"
        );
        let (dir, library) = with_stub();
        let out = compile(&dir, "good", &["--extern", &library], &source);
        assert!(!stderr(&out).contains("cannot be exposed"), "{}", stderr(&out));
    }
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
    // Such a value crosses as itself, and not as words and a text.
    for signature in ["pub fn f<T: Serialize>(x: &T, g: impl Fn(T))", "pub fn f<T: DeserializeOwned>(x: &T, g: &dyn Fn(&str) -> Option<T>)"] {
        let view = view(&format!("#[blood::visible] {signature} {{}}"));
        assert_eq!(view["functions"].find("name", "f")["elements"].list()[0]["name"].str(), "T", "{signature}");
    }
    // This one has only the fault that is asked for, so the closure beside the value is none.
    refused(
        "#[blood::visible] pub fn f<T: Serialize>(x: &T, g: impl Fn(u8)) {}
         #[blood::visible] pub fn h(x: *const str) {}",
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
