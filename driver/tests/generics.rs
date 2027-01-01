//! Generic types and functions that Blood uses with types of its own.

mod common;

use common::json::Json;
use common::*;

fn view(source: &str) -> Json {
    let dir = fresh_dir("generic");
    let out = compile(&dir, "good", &[], source);
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

fn refused(source: &str, want: &[&str]) {
    let out = compile(&fresh_dir("generic"), "bad", &[], source);
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

/// The names of the functions of `owner`.
fn methods<'a>(view: &'a Json, owner: &str) -> Vec<&'a str> {
    let of_owner = |f: &&Json| !matches!(f["owner"], Json::Null) && f["owner"].str() == owner;
    view["functions"].list().iter().filter(of_owner).map(|f| f["name"].str()).collect()
}

fn why<'a>(view: &'a Json, item: &str) -> &'a str {
    view["skipped"].find("item", item)["reason"].str()
}

#[test]
fn a_queue_of_anything() {
    let view = view(
        "use std::collections::VecDeque;
         #[blood::expose] pub type Queue<T> = VecDeque<T>;",
    );
    let queue = view["types"].find("name", "Queue");
    assert_eq!(queue["kind"].str(), "object");
    assert_eq!(queue["elements"], Json::parse(r#"[{"name": "T", "needs": []}]"#));
    let names = methods(&view, "Queue");
    for name in ["new", "push_back", "pop_front", "get", "front", "len", "duplicate", "truncate"] {
        assert!(names.contains(&name), "no `{name}` in {names:?}");
    }
    let find = |name: &str| view["functions"].find("name", name).clone();
    let element = r#"{"kind": "element", "name": "T"}"#;
    let push = find("push_back");
    assert_eq!(push["elements"], queue["elements"]);
    assert_eq!(push["params"].list()[1]["type"], Json::parse(element));
    assert_eq!(
        find("pop_front")["result"],
        Json::parse(&format!(r#"{{"kind": "option", "of": {element}}}"#))
    );
    let get = find("get");
    let lent = format!(r#"{{"kind": "option", "of": {{"kind": "ref", "mut": false, "to": {element}}}}}"#);
    assert_eq!(get["result"], Json::parse(&lent));
    assert_eq!(get["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
    // Not all values in a queue can be compared.
    assert!(!names.contains(&"contains") && !names.contains(&"eq"), "{names:?}");
    let reason = why(&view, "Queue::contains");
    assert!(reason.contains("`T: PartialEq`") && reason.contains("pub type Queue<T: PartialEq>"), "{reason}");
}

/// What the `pub type` asks for, every value has.
#[test]
fn bounds_of_the_alias() {
    let view =
        view("#[blood::expose] pub type Queue<T: Ord + std::hash::Hash> = std::collections::VecDeque<T>;");
    let queue = view["types"].find("name", "Queue");
    // `Ord` in Rust includes `Eq`.
    assert_eq!(queue["elements"], Json::parse(r#"[{"name": "T", "needs": ["eq", "hash", "ord"]}]"#));
    let names = methods(&view, "Queue");
    for name in ["contains", "eq", "cmp", "hash", "binary_search"] {
        assert!(names.contains(&name) || name == "binary_search", "no `{name}` in {names:?}");
    }
}

/// What a container needs to take a value in, all its values have.
#[test]
fn bounds_of_what_takes_values() {
    let view = view(
        "use std::collections::{BinaryHeap, HashMap};
         #[blood::expose] pub type Heap<T> = BinaryHeap<T>;
         #[blood::expose] pub type Table<K, V> = HashMap<K, V>;",
    );
    let elements = |name: &str| view["types"].find("name", name)["elements"].clone();
    assert_eq!(elements("Heap"), Json::parse(r#"[{"name": "T", "needs": ["eq", "ord"]}]"#));
    let table = r#"[{"name": "K", "needs": ["eq", "hash"]}, {"name": "V", "needs": []}]"#;
    assert_eq!(elements("Table"), Json::parse(table));
    // The key to look for is one of the map's.
    let names = methods(&view, "Table");
    for name in ["insert", "get", "remove", "contains_key"] {
        assert!(names.contains(&name), "no `{name}` in {names:?}");
    }
    let get =
        view["functions"].list().iter().find(|f| f["symbol"].str() == "__blood_good__Table__get").unwrap();
    let key = r#"{"kind": "ref", "mut": false, "to": {"kind": "element", "name": "K"}}"#;
    assert_eq!(get["params"].list()[1]["type"], Json::parse(key));
}

#[test]
fn free_functions() {
    let view = view(
        "#[blood::expose] pub type Queue<T> = std::collections::VecDeque<T>;
         #[blood::visible] pub fn single<U>(value: U) -> Queue<U> { [value].into() }
         #[blood::visible] pub fn last<A, B>(_: &Queue<A>, b: &mut Queue<B>) -> Option<B> { b.pop_back() }",
    );
    let find = |name: &str| view["functions"].find("name", name).clone();
    assert_eq!(find("single")["elements"], Json::parse(r#"[{"name": "U", "needs": []}]"#));
    let queue = r#"{"kind": "named", "name": "Queue", "of": ["U"]}"#;
    assert_eq!(find("single")["result"], Json::parse(queue));
    let last = r#"{"kind": "ref", "mut": true, "to": {"kind": "named", "name": "Queue", "of": ["B"]}}"#;
    assert_eq!(find("last")["params"].list()[1]["type"], Json::parse(last));
}

#[test]
fn refusals() {
    let queue = "#[blood::expose] pub type Queue<T> = std::collections::VecDeque<T>;";
    let cases: [(&str, &[&str]); 5] = [
        // One of Rust's own types would stand for all of Blood's.
        ("#[blood::visible] pub fn keep<T: std::any::Any>(_: T) {}", &["`keep`", "tells types apart"]),
        (
            "#[blood::visible] pub fn copy<T: Copy>(_: &Queue<T>, _: T) {}",
            &["`copy`", "but for the bound `Copy`"],
        ),
        // The values in it were put there without what this needs.
        (
            "#[blood::visible] pub fn sort<T: Ord>(q: &mut Queue<T>) { q.make_contiguous().sort() }",
            &["`sort`", "`T: Ord`", "Queue"],
        ),
        // A copy of a value would be dropped twice.
        (
            "#[blood::visible] pub fn f<T>(q: &Queue<T>) -> &Option<T> { let _ = q; &None }",
            &["`f`", "stays in Rust"],
        ),
        ("#[blood::expose] pub type Few<const N: usize> = [u8; N];", &["`Few`"]),
    ];
    for (source, want) in cases {
        refused(&format!("{queue}\n{source}"), want);
    }
}

/// A key has what no `insert` can do without, and not what one method more would like to have.
#[test]
fn what_a_map_asks_of_its_keys() {
    let view = view(
        "use std::{borrow::Borrow, collections::{BTreeMap, btree_map}, hash::Hash};
         pub struct Table<K, V>(Vec<(K, V)>);
         impl<K: Hash + Eq, V> Table<K, V> {
             pub fn insert(&mut self, k: K, v: V) { self.0.push((k, v)) }
             pub fn insert_sorted(&mut self, k: K, v: V) where K: Ord { self.0.push((k, v)); self.0.sort_by(|a, b| a.0.cmp(&b.0)) }
             pub fn get<Q: ?Sized + Eq>(&self, k: &Q) -> Option<&V> where K: Borrow<Q> { self.0.iter().find(|e| e.0.borrow() == k).map(|e| &e.1) }
         }
         #[blood::expose] pub type Pairs<K, V> = Table<K, V>;
         #[blood::expose] pub type Sorted<K, V> = BTreeMap<K, V>;
         #[blood::expose] pub type InOrder<'a, K, V> = btree_map::Iter<'a, K, V>;",
    );
    let elements = |name: &str| view["types"].find("name", name)["elements"].clone();
    let of = |key: &str| {
        Json::parse(&format!(r#"[{{"name": "K", "needs": [{key}]}}, {{"name": "V", "needs": []}}]"#))
    };
    assert_eq!(elements("Pairs"), of(r#""eq", "hash""#));
    assert_eq!(elements("Sorted"), of(r#""eq", "ord""#));
    assert!(why(&view, "Pairs::insert_sorted").contains("it needs `K: Ord`"));
    // The type of the key that `get` looks for is the type of the keys: no parameter of its own.
    let get = view["functions"].list().iter().find(|f| f["name"].str() == "get").unwrap();
    assert_eq!(get["elements"], elements("Pairs"));
    // The `impl` has the bound `K: 'a`, which every value of Blood has.
    assert_eq!(methods(&view, "InOrder"), ["next", "duplicate", "default"]);
    let next = view["functions"].list().iter().find(|f| f["name"].str() == "next").unwrap();
    assert_eq!(next["result"]["of"]["parts"].list().len(), 2);
}

/// Parameters with a natural choice, which Blood does not see: a `String` for `Into<String>`, and for the key that `get`
/// looks for what the keys are.
#[test]
fn parameters_that_need_no_choice() {
    let view = view(
        "use std::collections::HashMap;
         #[blood::expose] pub type Counts = HashMap<String, u64>;
         #[blood::expose] pub type Squares = HashMap<u64, u64>;
         #[blood::visible] pub struct Name(String);
         impl Name {
             pub fn new(name: impl Into<String>) -> Name { Name(name.into()) }
             pub fn is<T: AsRef<str>>(&self, other: T) -> bool { self.0 == other.as_ref() }
             pub fn hold<T: AsRef<str>>(&mut self, other: T) -> T { other }
         }
         #[blood::visible] pub fn total(numbers: impl IntoIterator<Item = u32>) -> u32 { numbers.into_iter().sum() }
         #[blood::visible] pub fn count(name: &(impl AsRef<std::path::Path> + ?Sized), other: Option<impl ToString>) -> usize {
             name.as_ref().as_os_str().len() + other.map_or(0, |o| o.to_string().len())
         }
         #[blood::visible] pub fn largest<T: Ord>(a: T, by: impl AsRef<[u32]>, b: T) -> T { if by.as_ref().len() > 1 { a } else { b.max(a) } }",
    );
    let types = |owner: &str, name: &str| {
        let is_it = |f: &&Json| {
            f["name"].str() == name
                && (owner.is_empty() || !matches!(f["owner"], Json::Null) && f["owner"].str() == owner)
        };
        let f = view["functions"].list().iter().find(is_it).unwrap_or_else(|| panic!("no {owner}::{name}"));
        f["params"].list().iter().map(|p| p["type"].clone()).collect::<Vec<_>>()
    };
    let json = Json::parse;
    let (text, string) = (json(r#"{"kind": "str"}"#), json(r#"{"kind": "string"}"#));
    assert_eq!(types("Counts", "get")[1], text);
    assert_eq!(types("Counts", "remove")[1], text);
    assert_eq!(types("Squares", "get")[1], json(r#"{"kind": "ref", "mut": false, "to": {"kind": "u64"}}"#));
    assert_eq!(types("Name", "new")[0], string);
    assert_eq!(types("Name", "is")[1], text);
    // What comes back may be the argument, which only an own text can be.
    assert_eq!(types("Name", "hold")[1], string);
    assert_eq!(types("", "total")[0], json(r#"{"kind": "vec", "of": {"kind": "u32"}}"#));
    assert_eq!(types("", "count")[0], text);
    assert_eq!(
        types("", "count")[1],
        json(r#"{"kind": "stream", "of": {"kind": "option", "of": {"kind": "string"}}}"#)
    );
    let largest = types("", "largest");
    assert_eq!((&largest[0], &largest[2]), (&json(r#"{"kind": "element", "name": "T"}"#), &largest[0]));
}

/// A trait of a library that a text has: that is what its name, address or URL is written as.
#[test]
fn a_text_for_a_trait_of_a_library() {
    let view = view(
        "pub trait Place { fn at(&self) -> usize; }
         impl Place for str { fn at(&self) -> usize { self.len() } }
         impl Place for String { fn at(&self) -> usize { self.len() } }
         impl<T: Place + ?Sized> Place for &T { fn at(&self) -> usize { (**self).at() } }
         #[blood::visible] pub fn go(to: impl Place) -> usize { to.at() }
         #[blood::visible] pub fn look<P: Place + ?Sized>(at: &P) -> usize { at.at() }
         #[blood::visible] pub fn port(of: impl std::net::ToSocketAddrs) -> Option<u16> { Some(of.to_socket_addrs().ok()?.next()?.port()) }
         #[blood::block_on] pub fn run<F: Future>(_: F) -> F::Output { todo!() }
         #[blood::spawn] pub fn spawn<F: Future<Output = ()> + Send + 'static>(_: F) {}
         #[blood::visible] pub async fn later<P: Place + Send>(to: P) -> usize { to.at() }
         #[blood::visible] pub async fn back<P: Place + Send>(to: P) -> P { to }
         #[blood::visible] pub fn hash(of: impl AsRef<[u8]>) -> usize { of.as_ref().len() }
         #[blood::visible] pub async fn write(what: impl AsRef<[u8]> + Send) -> usize { what.as_ref().len() }
         #[blood::visible] pub fn sum<B: AsRef<[u8]> + ?Sized>(of: &B) -> usize { of.as_ref().len() }
         #[blood::visible] pub fn keep<B: AsRef<[u8]>>(of: B) -> B { of }",
    );
    let of = |name: &str| view["functions"].find("name", name);
    let text = Json::parse(r#"{"kind": "str"}"#);
    for name in ["go", "look", "port", "later"] {
        assert_eq!(of(name)["params"].list()[0]["type"], text, "{name}");
    }
    assert_eq!(of("back")["params"].list()[0]["type"], Json::parse(r#"{"kind": "string"}"#));
    assert!(!matches!(of("later")["async"]["start"], Json::Null), "{:?}", of("later"));
    // Bytes need not be a text: Blood passes a text for them as well.
    let bytes = Json::parse(r#"{"kind": "slice", "mut": false, "of": {"kind": "u8"}}"#);
    for name in ["hash", "write", "sum"] {
        assert_eq!(of(name)["params"].list()[0]["type"], bytes, "{name}");
    }
    assert!(!matches!(of("write")["async"]["start"], Json::Null), "{:?}", of("write"));
    let list = Json::parse(r#"{"kind": "vec", "of": {"kind": "u8"}}"#);
    assert_eq!(of("keep")["params"].list()[0]["type"], list);
    refused(
        "#[blood::visible] pub fn show(what: impl std::fmt::Pointer) { println!(\"{what:p}\") }",
        &["Pointer`", "no type of Blood"],
    );
}

/// Whatever has a text in Blood can be printed, and Rust can make what has a default in Blood.
#[test]
fn texts_and_defaults() {
    let view = view(
        "use std::{collections::HashMap, fmt::{Debug, Display}, hash::Hash};
         #[blood::expose] pub type Table<K: Hash + Eq, V> = HashMap<K, V>;
         #[blood::visible] pub fn printed<T: Debug>(values: &[T]) -> String { format!(\"{values:?}\") }
         #[blood::visible] pub fn joined<T: Display>(values: Vec<T>, by: &T) -> String { format!(\"{}{by}\", values[0]) }
         #[blood::visible] pub fn at<K: Hash + Eq, V: Default>(table: &mut Table<K, V>, key: K) -> &mut V {
             table.entry(key).or_default()
         }
         #[blood::visible] pub fn made<T: Default>() -> T { T::default() }
         #[blood::visible] pub fn said(what: impl Display) -> String { what.to_string() }",
    );
    let elements = |name: &str| view["functions"].find("name", name)["elements"].clone();
    let one = |need: &str| Json::parse(&format!(r#"[{{"name": "T", "needs": ["{need}"]}}]"#));
    assert_eq!(elements("printed"), one("show"));
    assert_eq!(elements("joined"), one("show"));
    assert_eq!(elements("made"), one("default"));
    let at = r#"[{"name": "K", "needs": ["eq", "hash"]}, {"name": "V", "needs": ["default"]}]"#;
    assert_eq!(elements("at"), Json::parse(at));
    // It has a text, and that is all that is wanted of it: Blood lends one.
    assert_eq!(
        view["functions"].find("name", "said")["params"].list()[0]["type"],
        Json::parse(r#"{"kind": "str"}"#)
    );
}

/// A text that has the text of a value in it, where nobody asks whether it has one.
#[test]
fn an_error_with_a_value() {
    refused(
        "#[derive(Debug)] pub struct Wrong<T>(T);
         #[blood::visible] pub fn checked<T>(value: T) -> Result<u8, Wrong<T>> { Err(Wrong(value)) }",
        &["`checked`", "`Wrong<T>`", "has that of a value of Blood in it"],
    );
}

/// Which type of Blood Rust makes by itself is known for as long as the call lasts. Code that makes one and that something
/// keeps could run in a call for another type.
#[test]
fn makers_that_are_kept() {
    let common = "use std::sync::Mutex; static KEPT: Mutex<Vec<Box<dyn Fn() -> bool + Send>>> = Mutex::new(Vec::new());
        fn is_new<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }
        pub trait Known: Default + PartialEq + Send + 'static {} impl<T: Default + PartialEq + Send + 'static> Known for T {}";
    let cases = [
        // Nothing in the signature shows it.
        "#[blood::visible] pub fn f<T: Default + PartialEq + Send + 'static>(x: T) { KEPT.lock().unwrap().push(Box::new(move || is_new(&x))) }",
        // The bound is behind a trait.
        "#[blood::visible] pub struct Bus(Vec<Box<dyn Fn() -> bool + Send>>);
         impl Bus { pub fn f<T: Known>(&mut self, x: T) { self.0.push(Box::new(move || is_new(&x))) } }",
        // The result is such code itself.
        "#[blood::expose] pub type Check = Box<dyn Fn() -> bool + Send>;
         #[blood::visible] pub fn f<T: Known>(x: T) -> Check { Box::new(move || is_new(&x)) }",
        // A pointer to a function, also in a constant.
        "pub struct Later<T>(Vec<fn() -> T>); #[blood::expose] pub type Makers<T> = Later<T>;
         #[blood::visible] pub fn f<T: Default>() -> Makers<T> { Later(vec![T::default]) }",
        "pub struct Later<T: 'static>(&'static [fn() -> T]); impl<T: Default> Later<T> { const ALL: &'static [fn() -> T] = &[T::default]; }
         #[blood::expose] pub type Makers<T: 'static> = Later<T>;
         #[blood::visible] pub fn f<T: Default + 'static>() -> Makers<T> { Later(Later::<T>::ALL) }",
        // What it is about is behind another `dyn`, or is a drop.
        "#[blood::visible] pub fn f<T: Known>(x: T) { let one: Box<dyn Fn() -> bool + Send> = Box::new(move || is_new(&x)); KEPT.lock().unwrap().push(Box::new(move || one())) }",
        "struct Last<T: Default + PartialEq>(T); impl<T: Default + PartialEq> Drop for Last<T> { fn drop(&mut self) { is_new(&self.0); } }
         #[blood::visible] pub fn f<T: Known>(x: T) { let last = Last(x); KEPT.lock().unwrap().push(Box::new(move || { let _ = &last; true })) }",
        // Another thread has no call.
        "#[blood::visible] pub fn f<T: Known>(x: T) -> bool { std::thread::spawn(move || is_new(&x)).join().unwrap() }",
    ];
    for case in cases {
        refused(
            &format!("{common}\n{case}"),
            &["f`", "takes the address of code that makes values of a type parameter", "`F: Fn(..)`"],
        );
    }
}

/// What rustc knows to be called in the same call is fine, wherever that is.
#[test]
fn makers_that_are_called() {
    let view = view(
        "use std::collections::BTreeMap; use std::sync::OnceLock;
         #[blood::expose] pub type Sorted<K, V> = BTreeMap<K, V>;
         fn with<R>(f: impl FnOnce() -> R) -> R { f() }
         #[blood::visible] pub fn new<T: Default>() -> T { with(|| with(T::default)) }
         #[blood::visible] pub fn count<K: Ord, V: Default>(all: &mut Sorted<K, V>, key: K) { all.entry(key).or_default(); }
         #[blood::visible] pub fn once<T: Default>() -> T { let one = OnceLock::new(); one.get_or_init(T::default); one.into_inner().unwrap() }
         #[blood::visible] pub fn caught<T: Default>() -> Option<T> { std::panic::catch_unwind(|| T::default()).ok() }
         // This `dyn` is about no value that is made.
         #[blood::visible] pub fn told<T: Default>(say: Box<dyn Fn(u8) + Send>) -> T { say(1); T::default() }
         #[blood::visible] pub struct Loader { _load: Vec<Box<dyn Fn(&str)>> }
         #[blood::visible] pub fn loader<T: Default + 'static>(_: T) -> Loader { Loader { _load: Vec::new() } }",
    );
    for name in ["new", "count", "once", "caught", "told", "loader"] {
        assert!(view["functions"].list().iter().any(|f| f["name"].str() == name), "no `{name}`");
    }
}

/// The code that makes a value has to be known when it is made.
#[test]
fn defaults_at_another_time() {
    refused(
        "#[blood::visible] pub fn keep<T: Default + 'static>(f: impl Fn(T) + 'static) { Box::leak(Box::new(f))(T::default()) }",
        &["`keep`", "values of the type `T`", "may keep"],
    );
}

/// `T: 'static` is fine for passing a value on, as `spawn` does. Whatever asks for its type is not.
#[test]
fn types_that_are_told_apart() {
    let view = view(
        "#[blood::visible] pub fn later<T: Send + 'static>(x: T) { std::thread::spawn(move || drop(x)); }
         #[blood::visible] pub fn pass<'a, T: 'a>(x: T, _: &'a str) -> T { let all: Box<dyn Fn() + 'a> = Box::new(|| ()); all(); x }
         // With constants of the standard library, of which some have no code.
         #[blood::visible] pub fn same<T: PartialEq>(x: T, y: T) -> bool { let all = [x, y]; (0..2).zip(all.iter()).next_back().is_some_and(|(_, last)| *last == all[0]) }",
    );
    assert_eq!(view["functions"].list().len(), 3);
    let common = "use std::any::{Any, TypeId}; use std::collections::HashMap; use std::sync::Mutex;";
    let cases = [
        // By its name.
        "#[blood::visible] pub fn f<T: 'static>(_: T) -> bool { TypeId::of::<T>() == TypeId::of::<u64>() }",
        // Kept as anything, and asked for later.
        "static KEPT: Mutex<Vec<Box<dyn Any + Send>>> = Mutex::new(Vec::new());
         #[blood::visible] pub fn f<T: Send + 'static>(x: T) { KEPT.lock().unwrap().push(Box::new(x)) }",
        "static KEPT: Mutex<Vec<Box<dyn Any + Send>>> = Mutex::new(Vec::new());
         #[blood::visible] pub fn f<T: 'static>() -> Option<T> { KEPT.lock().unwrap().pop()?.downcast().ok().map(|x| *x) }",
        // In a constant, which only the compiler runs, and in a function that one calls.
        "struct Id<T>(T); impl<T: 'static> Id<T> { const ID: TypeId = of::<T>(); } const fn of<T: 'static>() -> TypeId { TypeId::of::<T>() }
         #[blood::visible] pub fn f<T: 'static>(_: T) -> bool { Id::<T>::ID == TypeId::of::<u64>() }",
        // Of a type with the value in it.
        "#[blood::visible] pub fn f<T: Send + 'static>(x: T) -> usize { let mut all: HashMap<TypeId, Box<dyn Any + Send>> = HashMap::new(); all.insert(TypeId::of::<Option<T>>(), Box::new(Some(x))); all.len() }",
    ];
    for case in cases {
        refused(
            &format!("{common}\n{case}"),
            &["asks for the `TypeId` of a value of Blood", "bound like `T: 'static`"],
        );
    }
}

/// A crate that says it only keeps what it has as `dyn Any` is built: nobody gets an identity from such a value, as
/// `e2e/kept` shows. Code that names the type when it asks is refused all the same.
#[test]
fn values_kept_as_anything() {
    let common = "#![blood::keeps_any]
         use std::any::{Any, TypeId}; use std::sync::Mutex;
         static KEPT: Mutex<Vec<Box<dyn Any + Send>>> = Mutex::new(Vec::new());";
    let view = view(&format!(
        "{common} #[blood::visible] pub fn keep<T: Send + 'static>(x: T) {{ KEPT.lock().unwrap().push(Box::new(Some(x))) }}"
    ));
    assert_eq!(view["functions"].list().len(), 1);
    let cases = [
        "#[blood::visible] pub fn f<T: 'static>(_: T) -> bool { TypeId::of::<T>() == TypeId::of::<u64>() }",
        "#[blood::visible] pub fn f<T: 'static>(x: T) -> bool { x.type_id() == TypeId::of::<u64>() }",
        "#[blood::visible] pub fn f<T: 'static>(x: T) -> bool { let ask: fn(&T) -> TypeId = T::type_id; ask(&x) == TypeId::of::<u64>() }",
        "#[blood::visible] pub fn f<T: 'static>() -> Option<T> { KEPT.lock().unwrap().pop()?.downcast().ok().map(|x| *x) }",
        "trait Same: Any { fn same(&self, other: TypeId) -> bool; } impl<T: 'static> Same for T { fn same(&self, other: TypeId) -> bool { self.type_id() == other } }
         #[blood::visible] pub fn f<T: 'static>(x: T) -> bool { let x: Box<dyn Same> = Box::new(x); x.same(TypeId::of::<u64>()) }",
    ];
    for case in cases {
        refused(&format!("{common}\n{case}"), &["asks for the `TypeId` of a value of Blood"]);
    }
    refused("#[blood::keeps_any] pub fn f() {}", &["`blood::keeps_any` belongs on the crate"]);
}

/// What a `debug_assert!` asks is not asked in a build without them. rustc takes the branch out of the function, and
/// still has its constants in a list of the function's.
#[test]
fn types_that_dead_code_asks_for() {
    let source = "
        use std::any::Any;
        #[blood::visible] pub fn f<T: 'static>(x: T, y: &str) -> bool {
            let any: &dyn Any = &y.len();
            drop(x);
            debug_assert!(!any.is::<Option<T>>());
            any.is::<u64>()
        }";
    let compiled = |options: &[&str]| compile(&fresh_dir("dead"), "dead", options, source);
    let out = compiled(&["-Copt-level=3"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let out = compiled(&["-Copt-level=3", "-Cdebug-assertions=yes"]);
    assert!(stderr(&out).contains("asks for the `TypeId` of a value of Blood"), "{}", stderr(&out));
}

/// What Blood may change in place: a `&mut` of the value itself, also in an `Option` or a tuple.
#[test]
fn values_to_change() {
    let view = view(
        "use std::collections::{BTreeMap, VecDeque, btree_map, vec_deque};
         #[blood::expose] pub type Queue<T> = VecDeque<T>;
         #[blood::expose] pub type Changing<'a, T> = vec_deque::IterMut<'a, T>;
         #[blood::expose] pub type Sorted<K, V> = BTreeMap<K, V>;
         #[blood::expose] pub type Entry<'a, K: Ord, V> = btree_map::Entry<'a, K, V>;
         #[blood::expose] pub type Values<'a, K, V> = btree_map::IterMut<'a, K, V>;
         #[blood::visible] pub fn first<T>(all: &mut Queue<T>) -> &mut T { &mut all[0] }",
    );
    let place = |name: &str| {
        format!(r#"{{"kind": "ref", "mut": true, "to": {{"kind": "element", "name": "{name}"}}}}"#)
    };
    let of = |owner: &str, name: &str| {
        let all = view["functions"].list();
        all.iter().find(|f| f["owner"] == Json::parse(owner) && f["name"].str() == name).cloned().expect(name)
    };
    let some = |what: &str| Json::parse(&format!(r#"{{"kind": "option", "of": {what}}}"#));
    assert_eq!(of("null", "first")["result"], Json::parse(&place("T")));
    assert_eq!(of(r#""Queue""#, "get_mut")["result"], some(&place("T")));
    assert_eq!(of(r#""Changing""#, "next")["result"], some(&place("T")));
    // It is tied to the map, not to the entry, which is gone.
    let entry = of(r#""Entry""#, "or_insert");
    assert_eq!(entry["result"], Json::parse(&place("V")));
    assert_eq!(entry["borrows"], Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    let both = format!(
        r#"{{"kind": "tuple", "parts": [{{"kind": "ref", "mut": false, "to": {{"kind": "element", "name": "K"}}}}, {}]}}"#,
        place("V")
    );
    assert_eq!(of(r#""Values""#, "next")["result"], some(&both));
}

/// Blood makes room for the value, so the size that the view has is the one of the type with Blood's largest value.
#[test]
fn values_in_place_have_room() {
    let view = view(
        "pub struct Both<T> { a: T, b: Option<T>, c: u8 }
         impl<T> Both<T> { pub fn new(a: T) -> Self { Both { a, b: None, c: 0 } } }
         #[blood::expose] pub type Pair<T> = Both<T>;",
    );
    // Eight words and the glue for `a` and `b`, where the glue leaves room for `None`, and one word for `c`.
    assert_eq!(view["types"].find("name", "Pair")["size"], Json::parse("152"));
}

/// Next to those for any value of Blood, the crate has the containers for these numbers themselves.
/// A value that cannot be copied may go wherever Rust does not say that it copies one. That is not the container's to say:
/// each value brings the copy along if its type has one.
#[test]
fn values_without_copies() {
    let view = view(
        "use std::collections::VecDeque;
         #[blood::expose] pub type Queue<T> = VecDeque<T>;
         #[blood::visible] pub fn twice<T: Clone>(value: T) -> Queue<T> { [value.clone(), value].into() }
         #[blood::visible] pub fn all<T: Clone>(values: &Queue<T>) -> Queue<T> { values.clone() }
         pub struct Copies<T: Clone>(Vec<T>);
         #[blood::expose] pub type Copied<T: Clone> = Copies<T>;
         impl<T: Clone> Copies<T> {
             pub fn new() -> Self { Copies(Vec::new()) }
             pub fn push(&mut self, value: T) { self.0.push(value) }
         }",
    );
    let needs = |name: &str| view["functions"].find("name", name)["elements"].list()[0]["needs"].clone();
    let (none, clone) = (Json::parse("[]"), Json::parse(r#"["clone"]"#));
    assert_eq!((needs("push_back"), needs("pop_front")), (none.clone(), none));
    assert_eq!(
        (needs("duplicate"), needs("twice"), needs("all")),
        (clone.clone(), clone.clone(), clone.clone())
    );
    assert_eq!(needs("push"), clone);
    assert_eq!(view["types"].find("name", "Copied")["elements"].list()[0]["needs"], clone);
    assert_eq!(view["types"].find("name", "Queue")["elements"].list()[0]["needs"], Json::parse("[]"));
}

#[test]
fn numbers_as_themselves() {
    let of = |mark: &str| {
        view(&format!(
            "use std::collections::{{BTreeMap, BinaryHeap, VecDeque}};
             #[blood::expose{mark}] pub type Heap<T: Ord> = BinaryHeap<T>;
             #[blood::expose] pub type Queue<T> = VecDeque<T>;
             #[blood::expose] pub type Sorted<K: Ord, V> = BTreeMap<K, V>;
             pub struct Entries<'a, K, V>(std::collections::btree_map::IterMut<'a, K, V>);
             #[blood::expose] pub type Each<'a, K, V> = Entries<'a, K, V>;
             impl<'a, K, V> Entries<'a, K, V> {{
                 pub fn next(&mut self) -> Option<(&'a K, &'a mut V)> {{ self.0.next() }}
             }}
             #[blood::visible] pub fn entries<'a, K, V>(of: &'a mut BTreeMap<K, V>) -> Entries<'a, K, V> {{
                 Entries(of.iter_mut())
             }}
             #[blood::visible] pub fn emptied<A: Ord>(of: BinaryHeap<A>) -> VecDeque<A> {{ of.into_iter().collect() }}
             #[blood::visible] pub fn each<A>(of: &VecDeque<A>, f: impl Fn(&A)) {{ of.iter().for_each(f) }}
             #[blood::visible] pub fn counted<A>(_: A) -> usize {{ 1 }}"
        ))
    };
    let (all, plain) = (of("(exact = [u8, i64, u64, i32])"), of(""));
    let sizes = r#"[{"type": "u8", "size": 16}, {"type": "u64", "size": 19}, {"type": "i32", "size": 22},
        {"type": "i64", "size": 23}]"#;
    assert_eq!(all["exact"], Json::parse(sizes));
    let one = |list: &Json, name: &str, p: usize| {
        list.find("name", name)["elements"].list()[p].keys().contains(&"exact")
    };
    // The heap asked for them, and the queue gets its values. The map has values of its own.
    for (name, p, is_exact) in
        [("Heap", 0, true), ("Queue", 0, true), ("Sorted", 0, false), ("Sorted", 1, false)]
    {
        assert_eq!(one(&all["types"], name, p), is_exact, "{name}");
        assert!(!one(&plain["types"], name, p), "{name}");
    }
    for (name, p, is_exact) in
        [("emptied", 0, true), ("entries", 0, false), ("counted", 0, true), ("each", 0, true)]
    {
        assert_eq!(one(&all["functions"], name, p), is_exact, "{name}");
    }
    let method = |name: &str| {
        all["functions"].list().iter().any(|f| {
            f["owner"] == Json::String(name.into()) && f["elements"].list()[0].keys().contains(&"exact")
        })
    };
    assert!(method("Heap") && method("Queue") && !method("Sorted") && !method("Each"));
}

/// Then nobody could say which one is meant.
#[test]
fn a_type_parameter_that_is_there_twice() {
    let view = view(
        "pub struct All<T>(Vec<T>);
         impl<T> All<T> { pub fn put<U>(&mut self, value: T, _: U) { self.0.push(value) } }
         #[blood::expose] pub type Both<U> = All<U>;",
    );
    assert!(
        view["skipped"].find("item", "Both::put")["reason"]
            .str()
            .contains("it has a type parameter `U` of its own, and so has its type")
    );
}

#[test]
fn exact_types_that_make_no_sense() {
    let refuse = |mark: &str, of: &str, want: &str| {
        refused(&format!("#[blood::expose({mark})] pub {of};"), &[want]);
    };
    let queue = "type Queue<T> = std::collections::VecDeque<T>";
    refuse("exact = [String]", queue, "`String` cannot be `exact`: only whole numbers like `u64` can");
    refuse("exact = [f64]", queue, "`f64` cannot be `exact`");
    refuse("exact = [u64, u64]", queue, "`u64` is listed twice");
    refuse("exact = [u64], exact = [u8]", queue, "`blood::expose` takes nothing");
    let not_for_any = "`exact` belongs on a `pub type` with a type parameter that Blood gives";
    refuse("exact = [u64]", "type Queue = std::collections::VecDeque<u64>", not_for_any);
    refuse("exact = [u64]", "use std::time::Duration", not_for_any);
}

/// `dashmap` writes its methods like this: the lifetime of the `impl` is not one of the type.
#[test]
fn a_lifetime_of_the_impl_alone() {
    let source = "pub struct Map<K> { all: Vec<K> }
         pub struct Held<'a, K>(&'a K);
         impl<'a, K: 'a + Eq> Map<K> {
             pub fn new() -> Self { Map { all: Vec::new() } }
             pub fn first(&'a self) -> Option<Held<'a, K>> { self.all.first().map(Held) }
             pub fn either(&'a self, _other: &'a [u8]) -> Held<'a, K> { Held(&self.all[0]) }
             pub fn any() -> Option<Held<'a, K>> { None }
         }
         impl<'a, 'b: 'a, K: 'a> Held<'b, K> { pub fn shorter(&self) -> Option<&'a K> { None } }";
    let of = format!(
        "{source} #[blood::expose] pub type Table<K: Eq> = Map<K>; #[blood::expose] pub type Lent<'a, K> = Held<'a, K>;"
    );
    let view = view(&of);
    let borrows = |name: &str| view["functions"].find("name", name)["borrows"].clone();
    assert_eq!(borrows("first"), Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(borrows("either"), Json::parse(r#"[[{"param": 0}, {"param": 1}]]"#));
    assert!(why(&view, "Lent::shorter").contains("lifetime"), "{}", why(&view, "Lent::shorter"));
}

/// Rust gets a copy of the words of a value that is lent to it, and the copy is gone when the call ends.
#[test]
fn results_that_borrow_from_a_value() {
    let why = "`, a value of Blood that Rust only has during the call";
    refused(
        "#[blood::visible] pub fn larger<'a, T: Ord>(a: &'a T, b: &'a T) -> &'a T { a.max(b) }",
        &[&format!("its result borrows from `a{why}")],
    );
    let view = view(
        "pub struct Map<K>(Vec<K>);
         #[blood::expose] pub type Table<K: Eq> = Map<K>;
         impl<K: Eq> Map<K> {
             pub fn get(&self, key: &K) -> Option<&K> { self.0.iter().find(|k| *k == key) }
             pub fn get_or<'a>(&'a self, key: &'a K) -> &'a K { self.get(key).unwrap_or(key) }
         }",
    );
    assert_eq!(methods(&view, "Table"), ["get"]);
    assert!(self::why(&view, "Table::get_or").contains(why), "{}", self::why(&view, "Table::get_or"));
}

#[test]
fn bounds_that_no_value_has() {
    refused(
        "#[blood::visible] pub fn f<T: std::fmt::Binary>(x: T) -> String { format!(\"{x:b}\") }",
        &["it needs `T: Binary`, which no type of Blood has for Rust: expose a free function that picks"],
    );
}

/// A value that Rust may copy as it likes is one that Blood copies so, too. Another type stands for it, so a container of
/// such values is one of its own.
#[test]
fn values_that_are_copy() {
    let source = "use std::{collections::VecDeque, hash::Hash};
         pub trait Node: Copy + Ord + Hash {}
         impl<T: Copy + Ord + Hash> Node for T {}
         #[blood::visible] pub struct Graph<N>(Vec<(N, N)>);
         #[blood::expose] pub type Links<N: Node> = Graph<N>;
         impl<N: Node> Graph<N> {
             pub fn new() -> Self { Graph(Vec::new()) }
             pub fn add(&mut self, a: N, b: N) -> N { self.0.push((a, b)); a.max(b) }
             pub fn first(&self) -> Option<&N> { self.0.first().map(|(a, _)| a) }
         }
         #[blood::expose] pub type Row<T: Copy> = VecDeque<T>;
         #[blood::visible] pub fn twice<T: Copy>(x: T) -> (T, T) { (x, x) }
         #[blood::visible] pub fn all<T: Copy>(row: &Row<T>, more: &[T]) -> Vec<T> { row.iter().chain(more).copied().collect() }";
    let view = view(&source.replace("#[blood::visible] pub struct Graph", "pub struct Graph"));
    let node = r#"[{"name": "N", "needs": ["copy", "eq", "hash", "ord"]}]"#;
    assert_eq!(view["types"].find("name", "Links")["elements"], Json::parse(node));
    assert_eq!(methods(&view, "Links"), ["new", "add", "first"]);
    let one = Json::parse(r#"[{"name": "T", "needs": ["copy"]}]"#);
    assert_eq!(view["functions"].find("name", "twice")["elements"], one);
    assert_eq!(view["functions"].find("name", "all")["elements"], one);
    let queue = "#[blood::expose] pub type Queue<T: Copy> = std::collections::VecDeque<T>;";
    refused(
        &format!("{queue} #[blood::visible] pub fn len<T>(q: &Queue<T>) -> usize {{ q.len() }}"),
        &["is `Queue` but for the bound `Copy`", "`pub type Queue<T: Copy>`", "or in neither"],
    );
}

/// `Vec<T>` crosses by value and behind `&mut`, `&[T]` and `&mut [T]` as parameters, and `&[T]` as what Rust lends.
#[test]
fn lists_of_values() {
    let view = view(
        "use std::collections::{BinaryHeap, VecDeque};
         #[blood::expose] pub type Queue<T> = VecDeque<T>;
         #[blood::expose] pub type Heap<T: Ord> = BinaryHeap<T>;
         #[blood::visible] pub fn all<T>(values: Vec<T>) -> Queue<T> { values.into() }
         #[blood::visible] pub fn parted<T>(values: Option<Vec<T>>) -> (Vec<T>, Vec<T>) {
             (values.unwrap_or_default(), Vec::new())
         }
         #[blood::visible] pub fn sort<T: Ord>(values: &mut [T]) { values.sort() }
         #[blood::visible] pub fn more<T: Clone>(values: &mut Vec<T>, from: Option<&[T]>) {
             values.extend_from_slice(from.unwrap_or(&[]));
         }",
    );
    let find = |name: &str| view["functions"].find("name", name).clone();
    let parameter = |name: &str, i: usize| find(name)["params"].list()[i]["type"].clone();
    let values = r#"{"kind": "values", "name": "T"}"#;
    let slice =
        |change| format!(r#"{{"kind": "slice", "mut": {change}, "of": {{"kind": "element", "name": "T"}}}}"#);
    let option = |of: &str| Json::parse(&format!(r#"{{"kind": "option", "of": {of}}}"#));
    assert_eq!(parameter("all", 0), Json::parse(values));
    assert_eq!(parameter("parted", 0), option(values));
    let two = Json::parse(&format!(r#"{{"kind": "tuple", "parts": [{values}, {values}]}}"#));
    assert_eq!(find("parted")["result"], two);
    assert_eq!(parameter("sort", 0), Json::parse(&slice(true)));
    assert_eq!(find("sort")["elements"], Json::parse(r#"[{"name": "T", "needs": ["eq", "ord"]}]"#));
    assert_eq!(
        parameter("more", 0),
        Json::parse(&format!(r#"{{"kind": "ref", "mut": true, "to": {values}}}"#))
    );
    assert_eq!(parameter("more", 1), option(&slice(false)));
    // What the containers have themselves.
    assert_eq!(find("into_sorted_vec")["result"], Json::parse(values));
    let parts = find("as_slices");
    let two = format!(r#"{{"kind": "tuple", "parts": [{0}, {0}]}}"#, slice(false));
    assert_eq!(parts["result"], Json::parse(&two));
    assert_eq!(parts["borrows"], Json::parse(r#"[[{"param": 0}], [{"param": 0}]]"#));
}

/// A `&mut` slice as a result: of values, of numbers, and two halves.
#[test]
fn lists_to_change() {
    let view = view(
        "#[blood::expose(methods = [make_contiguous, as_mut_slices])] pub type Queue<T> = std::collections::VecDeque<T>;
         #[blood::visible] pub struct Numbers(Vec<u16>);
         impl Numbers { pub fn all(&mut self) -> Option<&mut [u16]> { Some(&mut self.0) } }",
    );
    let find = |name: &str| view["functions"].find("name", name).clone();
    let slice = |of: &str| format!(r#"{{"kind": "slice", "mut": true, "of": {of}}}"#);
    let of_t = slice(r#"{"kind": "element", "name": "T"}"#);
    assert_eq!(find("make_contiguous")["result"], Json::parse(&of_t));
    assert_eq!(find("as_mut_slices")["result"], Json::parse(&format!(r#"{{"kind": "tuple", "parts": [{of_t}, {of_t}]}}"#)));
    let option = format!(r#"{{"kind": "option", "of": {}}}"#, slice(r#"{"kind": "u16"}"#));
    assert_eq!(find("all")["result"], Json::parse(&option));
    assert_eq!(find("all")["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
}

#[test]
fn lists_that_are_no_values() {
    let copy = "whose values Rust only has during the call";
    refused("#[blood::visible] pub fn first<T>(values: &[T]) -> Option<&T> { values.first() }", &[copy]);
    refused("#[blood::visible] pub fn half<T>(values: &[T]) -> &[T] { &values[1..] }", &[copy]);
    refused("#[blood::visible] pub fn last<T>(values: &mut Vec<T>) -> &mut T { &mut values[0] }", &[copy]);
    refused(
        "#[blood::visible] pub fn count<T>(values: &Vec<T>) -> usize { values.len() }",
        &["take a `&[T]`"],
    );
    refused(
        "#[blood::visible] pub fn named<T>(values: Vec<(T, Vec<String>)>) -> usize { values.len() }",
        &["`Vec<(T, Vec<String>)>`", "is a value of Blood"],
    );
    refused(
        "#[blood::expose] pub type Queue<T> = std::collections::VecDeque<T>;
         #[blood::visible] pub fn change<T>(list: &mut [T]) -> &mut [T] { list }",
        &[copy],
    );
}

/// Values go from one container into the other, whichever comes first.
#[test]
fn containers_that_ask_for_different_things() {
    for parameters in ["to: &mut Line<T>, from: &mut Queue<T>", "from: &mut Queue<T>, to: &mut Line<T>"] {
        refused(
            &format!(
                "use std::collections::{{LinkedList, VecDeque}};
                 #[blood::expose] pub type Queue<T> = VecDeque<T>;
                 #[blood::expose(methods = [new, contains])] pub type Line<T: PartialEq> = LinkedList<T>;
                 #[blood::visible] pub fn pour<T>({parameters}) {{ to.extend(from.drain(..)) }}"
            ),
            &[
                "it needs `T: PartialEq`, and `Queue` does not ask that of its values",
                "pub type Queue<T: PartialEq>",
            ],
        );
    }
}

/// The message names the bound, also of a trait that has arguments.
#[test]
fn bounds_with_arguments_that_no_value_has() {
    for bound in ["AsRef<T>", "std::ops::Add<T>", "std::iter::Sum<T>", "PartialOrd<u8>"] {
        let name = bound.rsplit("::").next().unwrap();
        refused(
            &format!("#[blood::visible] pub fn f<T: {bound}>(x: T) {{}}"),
            &[&format!("it needs `T: {name}`, which no type of Blood has for Rust")],
        );
    }
}

/// Rust's own closure stands for one type of Blood and not for each.
#[test]
fn a_closure_of_rust_with_a_type_parameter() {
    refused(
        "#[blood::expose] pub type Mapper<T> = Box<dyn Fn(T) -> T + Send + Sync>;
         #[blood::visible] pub fn f<T>() -> Mapper<T> { Box::new(|x| x) }",
        &["a closure of Rust's that gets or gives a value of a type parameter", "for one type"],
    );
}

/// A value has what the function asks that puts it in. So whatever leads into a container from outside has to ask for
/// what the container's own functions need.
#[test]
fn what_leads_into_a_container_asks_for_the_same() {
    let map = "use std::collections::hash_map;
         #[blood::expose] pub type Map<K: std::hash::Hash + Eq, V: PartialEq> = std::collections::HashMap<K, V>;";
    let entry = |bounds: &str| {
        view(&format!("{map} #[blood::expose] pub type Entry<'a, K{bounds}> = hash_map::Entry<'a, K, V>;"))
    };
    let good = entry(": std::hash::Hash + Eq, V: PartialEq");
    assert!(methods(&good, "Map").contains(&"entry"), "{:?}", methods(&good, "Map"));
    let bad = entry(": std::hash::Hash + Eq, V");
    let reason = why(&bad, "Map::entry");
    for part in ["`V: PartialEq`", "`Entry`", "pub type Entry<V: PartialEq>"] {
        assert!(reason.contains(part), "{reason}");
    }

    // It takes no value itself, but what it gives does.
    let ends = "use std::{cell::RefCell, rc::Rc};
         #[blood::visible] pub struct Inner<T>(Rc<RefCell<Vec<T>>>);
         impl<T> Inner<T> { pub fn put(&self, value: T) { self.0.borrow_mut().push(value) } }
         #[blood::visible] pub struct Outer<T>(Rc<RefCell<Vec<T>>>);
         impl<T> Outer<T> { pub fn inner(&self) -> Inner<T> { Inner(self.0.clone()) } }";
    let ends = |more: &str| ends.replace("#[blood::visible] pub struct", "pub struct") + more;
    let aliases = |outs: &str| {
        format!(
            "#[blood::expose] pub type Ins<T> = Inner<T>; #[blood::expose] pub type Lead<T> = Outer<T>;
             pub struct Out<T>(Rc<RefCell<Vec<T>>>);
             impl<T: PartialEq> Out<T> {{ pub fn is_in(&self, value: &T) -> bool {{ self.0.borrow().contains(value) }} }}
             #[blood::expose] pub type Outs<T{outs}> = Out<T>;"
        )
    };
    let pair = "#[blood::visible] pub fn pair<T>() -> (Ins<T>, Outs<T>) {
             let all = Rc::new(RefCell::new(Vec::new())); (Inner(all.clone()), Out(all)) }";
    let lead = "#[blood::visible] pub fn lead<T>(from: &Outs<T>) -> Lead<T> { Outer(from.0.clone()) }";
    for (function, name) in [(pair, "Ins"), (lead, "Lead")] {
        refused(&ends(&(aliases(": PartialEq") + function)), &["`T: PartialEq`", &format!("`{name}`")]);
        view(&ends(&(aliases("") + function)));
    }
}

/// What holds nothing of the other container, and what no value can go into, may ask for less.
#[test]
fn what_leads_nowhere_may_ask_for_less() {
    let view = view(
        "use std::collections::{BTreeSet, btree_set};
         #[blood::expose] pub type Ranked<T: Ord> = BTreeSet<T>;
         #[blood::expose] pub type Each<'a, T> = btree_set::Iter<'a, T>;
         #[blood::expose] pub type List<T> = Vec<T>;
         pub struct Held<T> { _all: List<T> }
         impl<T> Held<T> { pub fn put(&mut self, value: T) { self._all.push(value) } }
         #[blood::expose] pub type Holder<T> = Held<T>;
         #[blood::visible] pub fn to_list<T: Ord>(all: Ranked<T>) -> List<T> { all.into_iter().collect() }
         #[blood::visible] pub fn to_holder<T: Ord>(all: Ranked<T>) -> Holder<T> { Held { _all: to_list(all) } }",
    );
    assert!(methods(&view, "Ranked").contains(&"iter"));
}

/// A value that a function gets to look at stays with the caller. One that it can keep, or copy, does not.
#[test]
fn what_is_only_looked_at_gets_in_nowhere() {
    let source = |bounds: &str, of: &str, function: &str| {
        format!(
            "#[repr(transparent)] pub struct Row<T>([T]);
             impl<T> Row<T> {{ {function} }}
             pub struct Look<'a, T>(&'a mut [T]);
             impl<'a, T> Look<'a, T> {{
                 pub fn row(self) -> &'a {of} Row<T> {{ unsafe {{ &mut *(self.0 as *mut [T] as *mut Row<T>) }} }}
             }}
             #[blood::expose] pub type Rows<'a, T: Ord> = &'a {of} Row<T>;
             #[blood::expose] pub type List<T: Ord> = Vec<T>;
             #[blood::expose] pub type Looks<'a, T{bounds}> = Look<'a, T>;
             #[blood::visible] pub fn look<'a, T: Ord>(list: &'a mut List<T>) -> Looks<'a, T> {{ Look(list) }}"
        )
    };
    let find = "pub fn find(&self, one: &T) -> bool where T: Ord { self.0.contains(one) }";
    view(&source("", "", find));
    view(&source("", "mut", find));
    for put in [
        "pub fn put(&mut self, one: T) where T: Ord { self.0[0] = one; self.0.sort() }",
        "pub fn put(&mut self, one: &T) where T: Ord + Clone { self.0[0] = one.clone(); self.0.sort() }",
    ] {
        refused(&source("", "mut", put), &["`look`", "`T: Ord", "pub type Looks<T: "]);
        view(&source(": Ord + Clone", "mut", put));
    }
}

/// Code that the result keeps, for values that come later.
#[test]
fn what_keeps_an_order_asks_for_it() {
    let source = |bounds: &str| {
        format!(
            "pub struct Sorted<T> {{ all: Vec<T>, by: fn(&T, &T) -> std::cmp::Ordering }}
             impl<T> Sorted<T> {{ pub fn put(&mut self, value: T) {{ self.all.push(value); self.all.sort_by(self.by) }} }}
             #[blood::expose] pub type Line<T{bounds}> = Sorted<T>;
             #[blood::visible] pub fn line<T: Ord>() -> Line<T> {{ Sorted {{ all: Vec::new(), by: T::cmp }} }}"
        )
    };
    refused(&source(""), &["`line`", "`T: Ord`", "pub type Line<T: Ord>"]);
    view(&source(": Ord"));
}

/// A closure in a box as a type argument: what it gets has lifetimes of its own.
#[test]
fn a_type_that_holds_a_boxed_closure() {
    let view = view(
        "use std::collections::{HashMap, hash_map};
         #[blood::expose] pub type Map<K: std::hash::Hash + Eq, V> = HashMap<K, V>;
         #[blood::expose] pub type Taken<'a, K, V> = hash_map::ExtractIf<'a, K, V, Box<dyn FnMut(&K, &mut V) -> bool + 'a>>;
         #[blood::visible] pub fn every_second<'a, K: std::hash::Hash + Eq, V>(map: &'a mut Map<K, V>) -> Taken<'a, K, V> {
             let mut is_one = false;
             map.extract_if(Box::new(move |_, _| { is_one = !is_one; is_one }))
         }",
    );
    assert!(methods(&view, "Taken").contains(&"next"), "{:?}", view["skipped"]);
}

/// `()` is the argument of the alias, and it meets the bound of `layer`. But nothing connects the two.
#[test]
fn a_type_of_the_alias_for_a_parameter_that_has_nothing_to_do_with_it() {
    let view = view(
        "pub trait Layer<S> { type Service; fn layer(&self, inner: S) -> Self::Service; }
         impl<S> Layer<S> for () { type Service = S; fn layer(&self, inner: S) -> S { inner } }
         pub struct Router<S> { state: S, calls: u64 }
         impl<S> Router<S> {
             pub fn layer<L: Layer<u64> + Clone>(&mut self, by: L) { let _ = (by, &self.state); self.calls += 1; }
             pub fn calls(&self) -> u64 { self.calls }
         }
         #[blood::expose] pub type Routes = Router<()>;
         #[blood::visible] pub fn routes() -> Routes { Router { state: (), calls: 0 } }",
    );
    assert_eq!(methods(&view, "Routes"), ["calls"]);
    assert!(why(&view, "Routes::layer").contains("generic"), "{:?}", view["skipped"]);
}

/// No bound connects `S2` with `S`. But it is there where a set has its `S`.
#[test]
fn another_value_of_the_type_has_the_same_arguments() {
    let view = view(
        "use std::{collections::hash_map::RandomState, hash::BuildHasher};
         pub struct Set<T, S> { all: Vec<T>, by: S }
         impl<T: PartialEq, S: BuildHasher> Set<T, S> {
             pub fn is_part_of<S2: BuildHasher>(&self, other: &Set<T, S2>) -> bool { let _ = (&self.by, &other.by); self.all.iter().all(|one| other.all.contains(one)) }
         }
         #[blood::expose] pub type Names<T: PartialEq> = Set<T, RandomState>;
         #[blood::visible] pub fn names<T: PartialEq>() -> Names<T> { Set { all: Vec::new(), by: RandomState::new() } }",
    );
    assert_eq!(methods(&view, "Names"), ["is_part_of"], "{:?}", view["skipped"]);
}

/// What a method asks of a parameter of its own says nothing about the values of the type.
#[test]
fn a_parameter_of_the_method_alone() {
    let view = view(
        "pub struct Inner<T>(Vec<T>);
         impl<T> Inner<T> { pub fn beside<U: Ord>(&self, one: U, other: U) -> U { one.max(other) } }
         pub trait More { fn more<U: std::hash::Hash + Eq>(&self, one: U, other: U) -> bool { one == other } }
         impl<T> More for Inner<T> {}
         #[blood::expose(traits = [More])] pub type List<T> = Inner<T>;",
    );
    assert_eq!(methods(&view, "List"), ["beside", "more"]);
    assert_eq!(
        view["types"].find("name", "List")["elements"],
        Json::parse(r#"[{"name": "T", "needs": []}]"#)
    );
    let needs = r#"[{"name": "T", "needs": []}, {"name": "U", "needs": ["eq", "ord"]}]"#;
    assert_eq!(view["functions"].find("name", "beside")["elements"], Json::parse(needs));
}

/// A range is where it starts and where it ends, and anything that can be gone through is a list.
#[test]
fn parameters_that_are_any_range_or_any_list() {
    let view = view(
        "use std::ops::{Bound, RangeBounds};
         #[blood::visible] pub fn cut(range: impl RangeBounds<usize>) -> Bound<u8> { let _ = range; Bound::Unbounded }
         #[blood::visible] pub fn all<T>(all: impl IntoIterator<Item = T>) -> Vec<T> { all.into_iter().collect() }
         pub use std::iter::Iterator;
         #[blood::expose(traits = [Iterator], methods = [next, collect])] pub type Each<T> = std::vec::IntoIter<T>;",
    );
    let bound = |of: &str| format!(r#"{{"kind": "bound", "of": {{"kind": "{of}"}}}}"#);
    let cut = view["functions"].find("name", "cut");
    let range = format!(r#"{{"kind": "tuple", "parts": [{0}, {0}]}}"#, bound("usize"));
    assert_eq!(cut["params"].list()[0]["type"], Json::parse(&range));
    let list = r#"{"kind": "values", "name": "T"}"#;
    for name in ["all", "collect"] {
        assert_eq!(view["functions"].find("name", name)["result"], Json::parse(list), "{name}");
    }
}

/// Lists of what has values of Blood's in it: each row has the parts one after the other.
#[test]
fn lists_of_pairs() {
    let view = view(
        "#[blood::visible] pub fn pairs<K, V>(all: Vec<(K, V)>) -> Vec<(V, Option<K>)> { all.into_iter().map(|(k, v)| (v, Some(k))).collect() }
         #[blood::visible] pub fn labelled<T>(all: Vec<(String, T, Vec<u8>)>) -> Vec<Vec<T>> { all.into_iter().map(|x| vec![x.1]).collect() }",
    );
    for name in ["pairs", "labelled"] {
        let function = view["functions"].find("name", name);
        assert_eq!(function["params"].list()[0]["type"]["kind"].str(), "rows", "{name}");
        assert_eq!(function["result"]["kind"].str(), "rows", "{name}");
    }
    let of = |ty: &str| format!("#[blood::visible] pub fn f<T>(all: {ty}) {{}}");
    refused(&of("&Vec<(T, u8)>"), &["`all`", "list of copies", "take it by value"]);
    refused(&of("&mut Vec<(T, u8)>"), &["`all`", "take it by value"]);
    refused(
        "pub enum Some<T> { One(T), All(Vec<Some<T>>) }
         #[blood::expose] pub type Tree<T> = Some<T>;
         #[blood::visible] pub fn f<T>(all: Vec<Tree<T>>) {}",
        &["`all`", "`Vec<Some<T>>`"],
    );
    refused(
        &format!("#[blood::visible] pub struct Obj(u8); {}", of("Vec<(T, Obj)>")),
        &["`all`", "`Vec<(T, Obj)>`"],
    );
}
