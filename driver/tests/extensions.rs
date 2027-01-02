//! The methods that a type gets from a trait that `blood::expose` names.

mod common;

use common::json::Json;
use common::*;

fn view(source: &str) -> Json {
    let dir = fresh_dir("extension");
    let out = compile(&dir, "good", &[], source);
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

fn refused(source: &str, want: &[&str]) {
    let out = compile(&fresh_dir("extension"), "bad", &[], source);
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

fn names(view: &Json) -> Vec<String> {
    let of = |f: &Json| format!("{}::{}", f["owner"].str(), f["name"].str());
    let mut all: Vec<_> = view["functions"].list().iter().map(of).collect();
    all.sort();
    all
}

fn reason<'a>(view: &'a Json, item: &str) -> &'a str {
    let skipped = view["skipped"].list().iter().find(|s| s["item"].str() == item);
    skipped.unwrap_or_else(|| panic!("no {item} in {view:?}"))["reason"].str()
}

#[test]
fn listed_methods_of_a_trait() {
    let view = view(
        "pub use std::io::{Read, Write};
         #[blood::expose(methods = [read, write_all, shutdown_all, flush], traits = [Read, Write, Close])]
         pub use std::net::TcpStream;
         pub trait Close { fn shutdown_all(&self) -> bool; }
         impl Close for TcpStream { fn shutdown_all(&self) -> bool { self.shutdown(std::net::Shutdown::Both).is_ok() } }",
    );
    assert_eq!(
        names(&view),
        ["TcpStream::flush", "TcpStream::read", "TcpStream::shutdown_all", "TcpStream::write_all"]
    );
    let read = view["functions"].find("name", "read");
    assert_eq!(read["result"], Json::parse(r#"{"kind": "usize"}"#));
    assert_eq!(reason(&view, "TcpStream::read_to_end"), "not in the list of `blood::expose`");
}

/// Without a list, Blood gets every method that can cross. One of the type's own comes before one of a trait.
#[test]
fn every_method_of_a_trait() {
    let view = view(
        "pub trait Tools {
             fn len(&self) -> usize { 7 }
             fn twice(&self) -> usize { 2 }
             fn any<T: std::any::Any>(&self, value: T, other: std::marker::PhantomData<T>) {}
             fn made() -> Self where Self: Sized;
             fn sent(&self) -> u8 where Self: Send { 1 }
             fn cell(&self) -> u8 where Self: AsRef<str> { 1 }
             async fn later(&self) -> u8 { 1 }
         }
         impl<T: Default> Tools for std::collections::VecDeque<T> { fn made() -> Self { Self::new() } }
         #[blood::expose(traits = [Tools])] pub type Numbers = std::collections::VecDeque<f64>;",
    );
    let all = names(&view);
    for name in ["Numbers::twice", "Numbers::made", "Numbers::sent", "Numbers::len", "Numbers::len_"] {
        assert!(all.iter().any(|n| n == name), "{name} in {all:?}");
    }
    assert!(!all.iter().any(|n| n == "Numbers::cell"), "{all:?}");
    assert!(reason(&view, "Numbers::cell").contains("bounds"), "{view:?}");
    assert!(reason(&view, "Numbers::later").contains("block_on"), "{view:?}");
}

/// The trait has to be there for every lifetime that the type can have.
#[test]
fn a_trait_for_some_lifetimes_only() {
    refused(
        "pub trait Keep { fn keep(&self) {} }
         impl Keep for std::str::Chars<'static> {}
         #[blood::expose(traits = [Keep])] pub use std::str::Chars;",
        &["`Chars`", "`Keep`", "every lifetime"],
    );
    let view = view(
        "pub trait Rest { fn rest(&self) -> usize; }
         impl<'a> Rest for std::str::Chars<'a> { fn rest(&self) -> usize { self.as_str().len() } }
         #[blood::expose(methods = [as_str, rest], traits = [Rest])] pub use std::str::Chars;",
    );
    assert_eq!(names(&view), ["Chars::as_str", "Chars::rest"]);
}

/// A result can borrow what the trait says it does.
#[test]
fn borrows_through_a_trait() {
    let view = view(
        "pub trait Least { fn least(&self) -> Option<&str>; }
         impl Least for std::collections::BTreeSet<String> {
             fn least(&self) -> Option<&str> { self.iter().next().map(|s| s.as_str()) }
         }
         #[blood::expose(methods = [new, least], traits = [Least])]
         pub type Names = std::collections::BTreeSet<String>;",
    );
    let least = view["functions"].find("name", "least");
    assert_eq!(least["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
}

/// `next` of a trait makes a type one that Blood's `for` can go through, like Rust's iterators.
#[test]
fn next_of_a_trait() {
    let view = view(
        "pub trait Steps { fn next(&mut self) -> Option<u64>; }
         impl Steps for std::ops::Range<u64> { fn next(&mut self) -> Option<u64> { Iterator::next(self) } }
         impl Steps for std::fs::File { fn next(&mut self) -> Option<u64> { None } }
         #[blood::expose(methods = [next], traits = [Steps])] pub use std::fs::File;",
    );
    assert_eq!(names(&view), ["File::next"]);
}

#[test]
fn traits_that_make_no_sense() {
    let of = |traits: &str, rest: &str| {
        format!("{rest} #[blood::expose(methods = [flush], traits = {traits})] pub use std::fs::File;")
    };
    refused(&of("[Write]", ""), &["there is no trait `Write` in this module", "pub use"]);
    refused(&of("[Write, Write]", "pub use std::io::Write;"), &["`Write` is listed twice"]);
    refused(&of("Write", "pub use std::io::Write;"), &["blood::expose", "traits = [First]"]);
    let own = "pub trait Mine { fn flush(&self) {} }";
    refused(&of("[Mine]", own), &["`File`", "does not implement `Mine`"]);
    let of_type = "pub trait To<T> { fn flush(&self) {} } impl To<u8> for std::fs::Metadata {}";
    refused(&of("[To]", of_type), &["`File`", "does not implement `To`"]);
    refused(
        "mod inner { trait Hidden { fn a(&self) {} } impl Hidden for File {}
         #[blood::expose(methods = [a], traits = [Hidden])] pub use std::fs::File; }",
        &["`Hidden`", "cannot be named from the crate root"],
    );
    refused("#[blood::expose(traits = [A])] pub use std::mem::swap;", &["`swap`", "function"]);
}

/// Each `impl` of a trait with parameters says what they are. Where there is more than one, the names say which.
#[test]
fn a_trait_with_parameters() {
    let view = view(
        "pub use std::ops::Index;
         pub struct All<V>(Vec<V>);
         impl<V> Index<usize> for All<V> { type Output = V; fn index(&self, i: usize) -> &V { &self.0[i] } }
         impl<V> Index<&str> for All<V> { type Output = V; fn index(&self, i: &str) -> &V { &self.0[i.len()] } }
         impl<V> Index<(u8, bool)> for All<V> { type Output = V; fn index(&self, i: (u8, bool)) -> &V { &self.0[i.0 as usize] } }
         #[blood::expose(traits = [Index])] pub type Every<V> = All<V>;
         pub trait Put<X> { fn put(&mut self, x: X); }
         impl<V> Put<V> for All<V> { fn put(&mut self, x: V) { self.0.push(x) } }
         #[blood::expose(traits = [Put])] pub type One<V: PartialEq> = All<(V, V)>;",
    );
    let expected = ["Every::index_str", "Every::index_u8_bool", "Every::index_usize", "One::put"];
    assert_eq!(names(&view), expected);
    let by_text = view["functions"].find("name", "index_str");
    assert_eq!(by_text["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
}

/// A trait of the crate's own that every type has with itself as the parameter says nothing of one type, and takes no
/// name from what does.
#[test]
fn a_trait_that_every_type_has_with_itself() {
    let all = "pub trait Turns<T> { fn turn(self) -> T; } impl<T> Turns<T> for T { fn turn(self) -> T { self } } pub struct Dog<A>(A);";
    let mark = "#[blood::expose(traits = [Turns])] pub type Pet = Dog<u8>;";
    let view = view(&format!("{all} impl Turns<u8> for Dog<u8> {{ fn turn(self) -> u8 {{ self.0 }} }} {mark}"));
    assert_eq!(names(&view), ["Pet::turn"]);
    assert_eq!(view["functions"].find("name", "turn")["result"]["kind"].str(), "u8");
    refused(&format!("{all} {mark}"), &["`Pet` does not implement `Turns`"]);
}

/// What is for two borrows goes before what takes the values, and what cannot cross makes room for what can.
#[test]
fn a_trait_for_borrows() {
    let view = view(
        "pub use std::ops::{Add, Neg}; pub use std::iter::Extend;
         pub struct N(String);
         impl Add<N> for N { type Output = N; fn add(self, o: N) -> N { N(self.0 + &o.0) } }
         impl Add<&N> for N { type Output = N; fn add(self, o: &N) -> N { N(self.0 + &o.0) } }
         impl Add<&N> for &N { type Output = N; fn add(self, o: &N) -> N { N(format!(\"{}{}\", self.0, o.0)) } }
         impl Neg for &N { type Output = N; fn neg(self) -> N { N(self.0.chars().rev().collect()) } }
         impl<'a> Extend<&'a N> for N { fn extend<I: IntoIterator<Item = &'a N>>(&mut self, all: I) { for n in all { self.0 += &n.0 } } }
         impl Extend<String> for N { fn extend<I: IntoIterator<Item = String>>(&mut self, all: I) { self.0.extend(all) } }
         #[blood::expose(traits = [Add, Neg, Extend])] pub type Number = Kept<N>;
         pub struct Kept<T>(T);
         impl Add<&Kept<N>> for &Kept<N> { type Output = Kept<N>; fn add(self, o: &Kept<N>) -> Kept<N> { Kept(&self.0 + &o.0) } }
         impl Add<Kept<N>> for Kept<N> { type Output = Kept<N>; fn add(self, o: Kept<N>) -> Kept<N> { Kept(self.0 + o.0) } }
         impl Neg for &Kept<N> { type Output = Kept<N>; fn neg(self) -> Kept<N> { Kept(-&self.0) } }
         impl Extend<String> for Kept<N> { fn extend<I: IntoIterator<Item = String>>(&mut self, all: I) { self.0.extend(all) } }",
    );
    assert_eq!(names(&view), ["Number::add", "Number::extend", "Number::neg"]);
    let add = view["functions"].find("name", "add");
    assert_eq!(add["params"].list()[0]["type"]["kind"].str(), "ref");
    assert_eq!(add["params"].list()[1]["type"]["kind"].str(), "ref");
}

/// An `impl` for some lifetimes only could keep what Blood lends, whatever its parameters are.
#[test]
fn a_trait_with_parameters_for_some_lifetimes() {
    refused(
        "pub trait Keep<T> { fn keep(&self, t: T) {} }
         impl Keep<u8> for std::str::Chars<'static> {}
         #[blood::expose(traits = [Keep])] pub use std::str::Chars;",
        &["`Chars`", "`Keep`", "every lifetime"],
    );
    // The lifetime of the parameter is the one of the type: the value would hold the text.
    let view = view(
        "pub trait Keep<T> { fn keep(&mut self, t: T); fn len(&self) -> usize; }
         pub struct Texts<'a, N>(Vec<&'a str>, N);
         impl<'a, N> Keep<&'a str> for Texts<'a, N> {
             fn keep(&mut self, t: &'a str) { self.0.push(t) }
             fn len(&self) -> usize { self.0.len() }
         }
         #[blood::expose(traits = [Keep])] pub type Kept<'a> = Texts<'a, u8>;",
    );
    assert_eq!(names(&view), ["Kept::len"]);
    assert!(reason(&view, "Kept::keep").contains("lifetime"), "{view:?}");
}

const PICKED: &str = "
    pub trait Layer { fn name(&self) -> String; }
    #[blood::visible] pub struct Retry(u32);
    #[blood::visible] pub struct Timeout(u32);
    impl Layer for Retry { fn name(&self) -> String { format!(\"retry {}\", self.0) } }
    impl Layer for Timeout { fn name(&self) -> String { format!(\"timeout {}\", self.0) } }
    pub trait AsStore { type Data; fn data(&mut self) -> &mut Self::Data; }
    pub struct Shop<T>(T);
    impl<T> AsStore for Shop<T> { type Data = T; fn data(&mut self) -> &mut T { &mut self.0 } }
    impl<S: AsStore> AsStore for &mut S { type Data = S::Data; fn data(&mut self) -> &mut S::Data { (**self).data() } }
    pub trait Key { fn key(self) -> String; }
    impl Key for String { fn key(self) -> String { self } }
    pub struct Inner<T>(Vec<T>, Vec<String>);
    impl<T> Inner<T> {
        pub fn layer<L: Layer>(&mut self, layer: L) { self.1.push(layer.name()) }
        pub fn take_all(&mut self, mut store: impl AsStore<Data = T>, more: u32) -> u32 { let _ = store.data(); more }
        pub fn remove<I: IntoIterator<Item = D>, D: Key>(&mut self, all: I) { self.1.extend(all.into_iter().map(D::key)) }
        pub fn sum<const N: usize>(&self, of: [u64; N]) -> u64 { of.iter().sum() }
        pub fn lent<const N: usize>(&mut self, _: [&T; N]) -> [Option<&mut T>; N] { [const { None }; N] }
        pub fn plain(&self) -> usize { self.1.len() }
        pub fn replace(&mut self, by: impl AsRef<[u8]>) -> usize { by.as_ref().len() }
        pub fn add(&mut self, text: impl Into<String>) { self.1.push(text.into()) }
    }
    pub fn pick<L: Layer>(layer: &L) -> String { layer.name() }
";

/// Where several types could be meant, the bridge says which.
#[test]
fn types_that_the_mark_picks() {
    let view = view(&format!(
        "pub mod upstream {{ {PICKED} }}
         pub use upstream::Retry;
         pub use upstream::Timeout;
         #[blood::expose] pub type Store<T> = upstream::Shop<T>;
         #[blood::expose(with = [layer(L = Retry), layer(L = Timeout), take_all(store = &mut Store), remove(D = String),
             sum(N = 3), lent(N = 0), lent(N = 1), lent(N = 2), replace(by = &[u8]), add(text = _), add(text = String)])]
         pub type Linker<T> = upstream::Inner<T>;"
    ));
    let of_linker = view["functions"].list().iter().filter(|f| f["owner"] == Json::String("Linker".into()));
    let methods: Vec<_> = of_linker.map(|f| f["name"].str()).collect();
    assert_eq!(methods, ["layer_retry", "layer_timeout", "take_all", "remove", "sum", "lent_0", "lent_1", "lent_2", "plain", "replace", "add", "add_string"]);
    let find = |name: &str| view["functions"].find("name", name)["params"].list()[1]["type"].clone();
    assert_eq!(find("layer_timeout"), Json::parse(r#"{"kind": "named", "name": "Timeout"}"#));
    let store = r#"{"kind": "ref", "mut": true, "to": {"kind": "named", "name": "Store", "of": ["T"]}}"#;
    assert_eq!(find("take_all"), Json::parse(store));
    assert_eq!(find("remove")["of"]["of"]["kind"].str(), "string");
    assert_eq!(find("replace"), Json::parse(r#"{"kind": "slice", "mut": false, "of": {"kind": "u8"}}"#));
    assert_eq!(find("add_string")["kind"].str(), "string");
    // Without a copy of what it holds an array is no array for Blood: one argument for each, and a tuple.
    assert_eq!(find("sum"), Json::parse(r#"{"kind": "array", "of": {"kind": "u64"}, "len": 3}"#));
    let shape = |name: &str| {
        let f = view["functions"].find("name", name);
        let names: Vec<_> = f["params"].list().iter().map(|p| p["name"].str()).collect();
        (names.join(" "), f["result"]["kind"].str().to_string())
    };
    assert_eq!(shape("lent_0"), ("self".into(), "unit".into()));
    assert_eq!(shape("lent_1"), ("self _".into(), "option".into()));
    assert_eq!(shape("lent_2"), ("self __0 __1".into(), "tuple".into()));
}

/// `impl IntoIterator<Item = impl Into<Part>>` has two parameters, and the first says what the second is. A list of objects
/// is an object that has a name.
#[test]
fn a_type_that_follows_from_the_one_picked() {
    let view = view(
        "pub mod upstream {
             #[blood::visible] pub struct Expr(pub(crate) Box<u8>);
             pub struct Part(pub(crate) Box<u8>);
             impl From<Expr> for Part { fn from(e: Expr) -> Part { Part(e.0) } }
             pub struct Frame<T>(Vec<Part>, T);
             impl<T> Frame<T> {
                 pub fn select(mut self, all: impl IntoIterator<Item = impl Into<Part>>) -> Self { self.0.extend(all.into_iter().map(Into::into)); self }
                 pub fn sort(self, _by: Vec<Expr>) -> Self { self }
                 pub fn other(self, _by: Vec<Part>) -> Self { self }
             }
         }
         pub use upstream::Expr;
         #[blood::expose(methods = [new, push, len])] pub type Exprs = Vec<upstream::Expr>;
         #[blood::expose(with = [select(all = Exprs)])] pub type Frame<T> = upstream::Frame<T>;",
    );
    for name in ["select", "sort"] {
        assert_eq!(view["functions"].find("name", name)["params"].list()[1]["type"], Json::parse(r#"{"kind": "named", "name": "Exprs"}"#));
    }
    let why = view["skipped"].find("item", "Frame::other")["reason"].str();
    assert!(why.contains("needs a name: `#[blood::expose] pub type`"));
}

#[test]
fn types_that_the_mark_cannot_pick() {
    let bad = |with: &str, want: &[&str]| {
        let source = format!(
            "pub mod upstream {{ {PICKED} }}
             pub use upstream::Retry;
             #[blood::expose] pub type Store<T> = upstream::Shop<T>;
             #[blood::expose(with = [{with}])] pub type Linker<T> = upstream::Inner<T>;"
        );
        let out = compile(&fresh_dir("extensions"), "bad", &[], &source);
        assert_eq!(out.status.code(), Some(1), "accepted: {with}\n{}", stderr(&out));
        for part in want {
            assert!(stderr(&out).contains(part), "no `{part}` for {with} in\n{}", stderr(&out));
        }
    };
    bad("lager(L = Retry)", &["has no method `lager` of its own"]);
    bad("layer(M = Retry)", &["`layer` has no type parameter and no argument `M`"]);
    bad("layer(L = Other)", &["there is no type `Other` in this module"]);
    bad("layer(L = Store)", &["`Linker::layer`", "`L` cannot be `Store`"]);
    bad("layer(L = Retry), layer(L = Retry)", &["`layer` has `Retry` twice"]);
    bad("plain(L = Retry)", &["`plain` has no type parameter and no argument `L`"]);
    bad("layer(L)", &["`with = [method(T = Type)]`"]);
    bad("layer(L = 2)", &["`L` is a type, and `2` is none"]);
    bad("sum(N = Retry)", &["`N` is a number, and `Retry` is none"]);
    bad("sum(N = -1)", &["`with = [method(T = Type)]`"]);
    bad("sum(N = 2), sum(N = 2)", &["`sum` has `2` twice"]);
    bad("replace(by = &[Retry])", &["a slice in `with` is one of numbers or of texts, as `&[u8]`"]);
    bad("replace(by = &mut [u8])", &["`with = [method(T = Type)]`"]);
    bad("lent(N = 5)", &["`Linker::lent`", "`[&T; 5]`, which cannot cross to Blood"]);
}

/// A method of the type goes first, as in Rust. The one of the trait keeps its name with a `_`.
#[test]
fn methods_of_a_trait_whose_name_is_taken() {
    let view = view(
        "pub trait Grow<T> { fn grow(&mut self, by: T); }
         pub trait More { fn more(&self) -> u32; }
         pub mod upstream { pub struct Plant<T>(pub u32, T); impl<T> Plant<T> { pub fn grow(&mut self) { self.0 += 1 } pub fn more(&self) -> u32 { 1 } pub fn more_(&self) -> u32 { 2 } } }
         impl<T> Grow<u32> for upstream::Plant<T> { fn grow(&mut self, by: u32) { self.0 += by } }
         impl<T> More for upstream::Plant<T> { fn more(&self) -> u32 { 3 } }
         #[blood::expose(traits = [Grow, More])] pub type Plant = upstream::Plant<u8>;",
    );
    assert_eq!(names(&view), ["Plant::grow", "Plant::grow_", "Plant::more", "Plant::more_"]);
    assert!(reason(&view, "Plant::more_").contains("a method of its own"), "{view:?}");
}

/// `borrow` of several `Borrow<T>`: only the result says which one is meant, so the wrapper has to.
#[test]
fn a_trait_whose_parameter_only_the_result_has() {
    let view = view(
        "pub use std::borrow::Borrow;
         pub struct Ids<T>(Vec<u32>, T);
         impl<T> Borrow<[u32]> for Ids<T> { fn borrow(&self) -> &[u32] { &self.0 } }
         #[blood::expose(traits = [Borrow])] pub type Numbers = Ids<u8>;",
    );
    assert!(names(&view).iter().any(|name| name.starts_with("Numbers::borrow")), "{view:?}");
}

/// A name for the error with one parameter leaves it a text with others.
#[test]
fn a_generic_error_with_a_name_for_some_parameters() {
    let view = view(
        "pub mod upstream {
             #[derive(Debug)] pub struct Full<T>(T);
             impl<T> Full<T> { pub fn element(self) -> T { self.0 } }
             pub struct Shelf<T>(Vec<T>);
             impl<T> Shelf<T> {
                 pub fn push(&mut self, x: T) -> Result<(), Full<T>> { Err(Full(x)) }
                 pub fn label<'a>(&mut self, text: &'a str) -> Result<(), Full<&'a str>> { Err(Full(text)) }
             }
         }
         #[blood::expose] pub type Left<T> = upstream::Full<T>;
         #[blood::expose] pub type Shelf<T> = upstream::Shelf<T>;",
    );
    assert_eq!(names(&view), ["Left::element", "Shelf::label", "Shelf::push"]);
    assert_eq!(view["functions"].find("name", "push")["error"]["name"].str(), "Left");
    assert_eq!(view["functions"].find("name", "label")["error"]["name"].str(), "Full");
    assert_eq!(view["types"].find("name", "Full")["kind"].str(), "message");
}

const ENTRIES: &str = "
    pub mod upstream {
        pub struct Full<'a, T>(pub &'a mut T);
        pub struct Empty<'a, T>(pub &'a mut T);
        pub enum Entry<'a, T> { Full(Full<'a, T>), Empty { place: Empty<'a, T>, hint: u32 }, Gone }
        pub struct Token(u32);
        pub enum Seen<'a, T> { Word(&'a str), Value(&'a T), Both(Token, T) }
        pub enum Odd<T> { Change(T), Lists(super::Token, Vec<Vec<String>>) }
        pub enum Changing<'a, T> { One(&'a mut super::Token), Other(T) }
        pub enum Growing<T> { #[non_exhaustive] One(T, super::Token), Other }
    }
    #[blood::expose] pub type Full<'a, T> = upstream::Full<'a, T>;
    #[blood::expose] pub type Empty<'a, T> = upstream::Empty<'a, T>;
    #[blood::visible] pub struct Token(u32);
";

/// An enum that is an object has one function that takes it apart.
#[test]
fn the_variants_of_an_object() {
    let view = view(&format!("{ENTRIES} #[blood::expose] pub type Entry<'a, T> = upstream::Entry<'a, T>;"));
    let variant = view["functions"].find("name", "variant");
    assert_eq!(variant["owner"].str(), "Entry");
    let parts = |name: &str| format!(r#"{{"kind": "named", "name": "{name}", "of": ["T"]}}"#);
    let want = format!(
        r#"{{"kind": "parts", "name": "Entry.Variant", "variants": [
            {{"name": "Full", "fields": [{{"name": "0", "type": {}}}]}},
            {{"name": "Empty", "fields": [{{"name": "place", "type": {}}}, {{"name": "hint", "type": {{"kind": "u32"}}}}]}},
            {{"name": "Gone", "fields": []}}]}}"#,
        parts("Full"),
        parts("Empty")
    );
    assert_eq!(variant["result"], Json::parse(&want));
    // Each part borrows what the enum has borrowed.
    let source = r#"[{"param": 0, "lifetime": 0}]"#;
    assert_eq!(variant["borrows"], Json::parse(&format!("[{source}, {source}]")));
}

/// Without a name for an object in it the enum stays whole.
#[test]
fn variants_that_cannot_cross() {
    let why = |types: &str, item: &str| reason(&view(&format!("{ENTRIES} {types}")), item).to_string();
    let seen = why("#[blood::expose] pub type Seen<'a, T> = upstream::Seen<'a, T>;", "Seen::variant");
    assert!(seen.contains("holds a `upstream::Token` in `Both`"), "{seen}");
    let held = why("#[blood::expose] pub type Held<'a, T> = upstream::Changing<'a, T>;", "Held::variant");
    assert!(held.contains("`&mut`"), "{held}");
    let growing = why("#[blood::expose] pub type Growing<T> = upstream::Growing<T>;", "Growing::variant");
    assert!(growing.contains("may get more fields in `One`"), "{growing}");
    let odd = why("#[blood::expose] pub type Odd<T> = upstream::Odd<T>;", "Odd::variant");
    assert!(odd.contains("data of any size"), "{odd}");
}

/// A crate that turns on the features of the variants that are not stable can name them all.
#[test]
fn variants_that_are_not_stable() {
    let view = view(
        "#![feature(io_error_more, io_error_inprogress, io_error_uncategorized)]
         #[blood::expose] pub use std::io::ErrorKind;",
    );
    let variant = view["functions"].find("name", "variant");
    assert_eq!(variant["owner"].str(), "ErrorKind");
    let variants = variant["result"]["variants"].list();
    for name in ["NotFound", "FilesystemLoop", "InProgress"] {
        assert!(variants.iter().any(|v| v["name"].str() == name), "no `{name}` in {variants:?}");
    }
}

/// Another crate, for functions that the bridge can't mark where they are.
fn upstream(source: &str) -> (FreshDir, String) {
    let dir = fresh_dir("upstream");
    std::fs::write(dir.join("upstream.rs"), source).unwrap();
    let out = std::process::Command::new(BLOOD_RUSTC).args(["rustc", "--edition=2024", "--crate-type=rlib", "--crate-name=upstream", "--out-dir"])
        .arg(&*dir).arg(dir.join("upstream.rs")).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let library = format!("upstream={}", dir.join("libupstream.rlib").display());
    (dir, library)
}

/// A function for all types with a trait of the crate's, for one that has parameters. What follows from it is known.
#[test]
fn a_type_with_parameters_for_a_free_function() {
    let (dir, library) = upstream(
        "
             use std::collections::HashMap;
             use std::hash::Hash;
             pub struct Graph<N, E>(Vec<N>, Vec<(u32, u32, E)>);
             pub trait Base { type Id: Copy + Eq + Hash; type Edge; }
             impl<N, E> Base for Graph<N, E> { type Id = u32; type Edge = E; }
             impl<G: Base> Base for &G { type Id = G::Id; type Edge = G::Edge; }
             pub trait Edges: Base { fn from(self, a: Self::Id) -> Vec<(Self::Id, Self::Edge)>; }
             impl<'a, N, E: Clone> Edges for &'a Graph<N, E> { fn from(self, a: u32) -> Vec<(u32, E)> { self.1.iter().filter(|e| e.0 == a).map(|e| (e.1, e.2.clone())).collect() } }
             pub trait Count: Base { fn count(&self) -> usize; }
             impl<N, E> Count for Graph<N, E> { fn count(&self) -> usize { self.0.len() } }
             impl<G: Count> Count for &G { fn count(&self) -> usize { (**self).count() } }
             pub fn count<G: Count>(graph: G) -> usize { graph.count() }
             pub fn lent<G: Count>(graph: &G) -> usize { graph.count() }
             pub fn costs<G, F>(graph: G, start: G::Id, goal: Option<G::Id>, mut cost: F) -> HashMap<G::Id, u32>
             where G: Edges, F: FnMut(G::Id) -> u32 { let _ = goal; graph.from(start).into_iter().map(|(id, _)| (id, cost(id))).collect() }
        ",
    );
    let out = compile(&dir, "good", &["--extern", &library], "
         #[blood::expose(methods = [])] pub type Di<N, E: Clone> = upstream::Graph<N, E>;
         #[blood::expose(methods = [])] pub type Other<N> = upstream::Graph<N, String>;
         #[blood::expose(with = [count(G = &Di), count(G = &Other)])] pub use upstream::count;
         #[blood::expose(with = [lent(G = Di)])] pub use upstream::lent;
         #[blood::expose(with = [costs(G = &Di)])] pub use upstream::costs;",
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let view = Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap());
    let find = |name: &str| view["functions"].find("name", name).clone();
    let graph = Json::parse(r#"{"kind": "ref", "mut": false, "to": {"kind": "named", "name": "Di", "of": ["N", "E"]}}"#);
    assert_eq!(find("count_other")["elements"], Json::parse(r#"[{"name": "N", "needs": []}]"#));
    for name in ["count_di", "lent", "costs"] {
        assert_eq!(find(name)["params"].list()[0]["type"], graph, "{name}");
        assert_eq!(find(name)["elements"], Json::parse(r#"[{"name": "N", "needs": []}, {"name": "E", "needs": ["clone"]}]"#), "{name}");
    }
}

#[test]
fn types_that_a_free_function_cannot_have() {
    let (dir, library) = upstream("pub trait Count { fn count(&self) -> usize; } impl Count for Vec<u8> { fn count(&self) -> usize { self.len() } } pub fn count<G: Count>(all: &G) -> usize { all.count() }");
    for (with, want) in [
        ("count(G = Line), count(G = Line)", "`count` has `Line` twice"),
        ("counts(G = Line)", "the mark is on `count`, and not on `counts`"),
        ("count(G = Line), counts(G = Line)", "the mark is on `count`, and not on `counts`"),
        ("count(G = Line)", "`G` cannot be `Line`: the bounds of `count` do not hold then"),
    ] {
        let source = format!("#[blood::expose] pub type Line<T> = std::collections::VecDeque<T>; #[blood::expose(with = [{with}])] pub use upstream::count;");
        let out = compile(&dir, "bad", &["--extern", &library], &source);
        assert!(!out.status.success() && stderr(&out).contains(want), "{with}: {}", stderr(&out));
    }
}
