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
    // The lifetime of the parameter is the one of the type: the value holds the text, and Blood its owner for it.
    let view = view(
        "pub trait Keep<T> { fn keep(&mut self, t: T); fn len(&self) -> usize; }
         pub struct Texts<'a, N>(Vec<&'a str>, N);
         impl<'a, N> Keep<&'a str> for Texts<'a, N> {
             fn keep(&mut self, t: &'a str) { self.0.push(t) }
             fn len(&self) -> usize { self.0.len() }
         }
         #[blood::expose(traits = [Keep])] pub type Kept<'a> = Texts<'a, u8>;",
    );
    assert_eq!(names(&view), ["Kept::keep", "Kept::len"]);
    let keeps = r#"[{"param": 0, "lifetime": 0, "from": [{"param": 1}]}]"#;
    assert_eq!(view["functions"].find("name", "keep")["keeps"], Json::parse(keeps));
}

/// A method of a trait is there as it is, and once more for what the mark picks.
#[test]
fn a_method_of_a_trait_with_and_without_a_pick() {
    let view = view(
        "pub use std::iter::Extend;
         pub struct Inner<T>(Vec<T>);
         impl<T> Extend<T> for Inner<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, all: I) { self.0.extend(all) } }
         #[blood::expose] pub type Asked<T> = Box<dyn Iterator<Item = T>>;
         #[blood::expose(traits = [Extend], with = [extend(iter = _), extend(iter = Asked)])] pub type Kept<T> = Inner<T>;",
    );
    let all = view["functions"].list().iter().filter(|f| f["owner"] == Json::String("Kept".into()));
    assert_eq!(all.map(|f| f["name"].str()).collect::<Vec<_>>(), ["extend", "extend_asked"]);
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
    assert_eq!(
        methods,
        [
            "layer_retry",
            "layer_timeout",
            "take_all",
            "remove",
            "sum",
            "lent_0",
            "lent_1",
            "lent_2",
            "plain",
            "replace",
            "add",
            "add_string"
        ]
    );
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
        assert_eq!(
            view["functions"].find("name", name)["params"].list()[1]["type"],
            Json::parse(r#"{"kind": "named", "name": "Exprs"}"#)
        );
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
    bad("layer(L = (Retry, Other))", &["there is no type `Other` in this module"]);
    bad("layer(L = (Retry, 2))", &["`with = [method(T = Type)]`"]);
    bad("layer(L = (Retry))", &["`with = [method(T = Type)]`"]);
    bad("layer(L = (Retry, u8))", &["`L` cannot be `(Retry, u8)`"]);
    bad("lent(N = 13)", &["`Linker::lent`", "`[&T; 13]`, which cannot cross to Blood"]);
}

/// A tuple for a parameter, as the types of a function of a module of WebAssembly. Where the last type alone does not say
/// which function it is, all of them are in its name.
#[test]
fn tuples_that_the_mark_picks() {
    let view = view(
        "pub trait Value: Sized { fn sum(self) -> u32; fn of(n: u32) -> Self; }
         impl Value for u32 { fn sum(self) -> u32 { self } fn of(n: u32) -> u32 { n } }
         impl Value for () { fn sum(self) -> u32 { 0 } fn of(_: u32) {} }
         impl Value for (u32, u64) { fn sum(self) -> u32 { self.0 } fn of(n: u32) -> Self { (n, 1) } }
         impl Value for (Own, u32) { fn sum(self) -> u32 { self.1 } fn of(n: u32) -> Self { (Own(1), n) } }
         #[blood::visible] pub struct Own(u8);
         pub mod upstream { use super::Value; pub struct Code<T>(pub T); impl<T> Code<T> {
             pub fn call<P: Value, R: Value>(&self, p: P) -> R { R::of(p.sum()) }
             pub fn load<P: Value>(&self, all: Vec<P>) -> u32 { all.into_iter().map(P::sum).sum() }
             pub fn make<R: Value>(&self) -> R { R::of(3) } } }
         #[blood::expose(with = [
             call(P = (u32, u64), R = u32), call(P = (), R = u32), call(P = u32, R = ()), load(P = (u32, u64)), make(R = (Own, u32)),
         ])] pub type Code = upstream::Code<u8>;",
    );
    let all = names(&view);
    for name in ["Code::call_u32_u64_u32", "Code::call_unit_u32", "Code::call_unit", "Code::load", "Code::make"] {
        assert!(all.iter().any(|other| other == name), "no {name} in {all:?}");
    }
    let make = &view["functions"].find("name", "make")["result"];
    assert_eq!(make["parts"].list().len(), 2);
}

/// The parameters of an `impl` of a trait are open where the type does not say them: the mark does.
#[test]
fn what_the_mark_picks_for_a_trait() {
    let source = |with: &str| {
        format!(
            "pub use std::{{cmp::PartialEq, convert::From}};
             pub struct Few<T, S>(Vec<T>, S);
             impl<T, const N: usize> From<[T; N]> for Few<T, u8> {{ fn from(all: [T; N]) -> Self {{ Few(all.into(), 0) }} }}
             impl<T> From<Vec<T>> for Few<T, u8> {{ fn from(all: Vec<T>) -> Self {{ Few(all, 0) }} }}
             impl<T: PartialEq, S, S2> PartialEq<Few<T, S2>> for Few<T, S> {{ fn eq(&self, other: &Few<T, S2>) -> bool {{ self.0 == other.0 }} }}
             #[blood::expose] pub type Other<T: PartialEq> = Few<T, u16>;
             #[blood::expose(traits = [From, PartialEq], with = [{with}])] pub type List<T: PartialEq> = Few<T, u8>;"
        )
    };
    let view = view(&source("from(N = 2), from(N = 3), eq(S2 = u16), eq(S2 = u8)"));
    let all = names(&view);
    for name in ["List::from", "List::from_2", "List::from_3", "List::eq_u16", "List::eq_u8"] {
        assert!(all.iter().any(|other| other == name), "no {name} in {all:?}");
    }
    assert!(!view["skipped"].list().iter().any(|s| s["item"].str() == "List::from_array"), "{view:?}");
    for (with, want) in [
        ("from(M = 2)", "no `impl` of a trait that the mark of `List` names has a `from` for what `2` picks"),
        ("into(N = 2)", "`List` has no method `into` of its own"),
    ] {
        let out = compile(&fresh_dir("extensions"), "bad", &[], &source(with));
        assert!(!out.status.success() && stderr(&out).contains(want), "no `{want}` in\n{}", stderr(&out));
    }
}

/// A trait whose only `impl` has an open parameter is there for what the mark picks, and only then.
#[test]
fn a_trait_that_is_there_for_what_the_mark_picks() {
    let source = |with: &str| {
        format!(
            "pub trait Marks<N> {{ fn is_marked(&self, at: &N) -> bool; }}
             impl<N: Copy + Into<u32>> Marks<N> for std::time::Instant {{ fn is_marked(&self, at: &N) -> bool {{ (*at).into() == 1 }} }}
             #[blood::expose(traits = [Marks]{with})] pub use std::time::Instant as Map;"
        )
    };
    let all = names(&view(&source(", with = [is_marked(N = u16)]")));
    assert!(all.iter().any(|name| name == "Map::is_marked_u16"), "{all:?}");
    for with in ["", ", with = [is_marked(N = String)]"] {
        let out = compile(&fresh_dir("extensions"), "bad", &[], &source(with));
        assert!(!out.status.success() && stderr(&out).contains("does not implement `Marks`"), "{}", stderr(&out));
    }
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
    let all = ["Plant::f0", "Plant::grow", "Plant::grow_", "Plant::more", "Plant::more_", "Plant::set_f0"];
    assert_eq!(names(&view), all);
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
    let growing = why("#[blood::expose] pub type Growing<T> = upstream::Growing<T>;", "Growing::variant");
    assert!(growing.contains("may get more fields in `One`"), "{growing}");
}

/// A `&mut` of an object, and data of any size next to an object.
#[test]
fn variants_with_more_than_words() {
    let view = view(&format!(
        "{ENTRIES} #[blood::expose] pub type Held<'a, T> = upstream::Changing<'a, T>;
         #[blood::expose] pub type Odd<T> = upstream::Odd<T>;
         impl Token {{ pub fn grow(&mut self) {{}} }}"
    ));
    let held = view["functions"].list().iter().find(|f| f["owner"].str() == "Held").unwrap();
    assert_eq!(held["result"]["variants"].list()[0]["fields"].list()[0]["type"]["kind"].str(), "ref");
    // Blood calls the methods of what is lent by where it is.
    assert!(view["functions"].find("name", "grow")["lent_symbol"].str().contains("0lent"));
    let odd = view["functions"].list().iter().find(|f| f["owner"].str() == "Odd").unwrap();
    assert_eq!(odd["result"]["variants"].list()[1]["fields"].list()[1]["type"]["kind"].str(), "stream");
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
    let out = std::process::Command::new(BLOOD_RUSTC)
        .args(["rustc", "--edition=2024", "--crate-type=rlib", "--crate-name=upstream", "--out-dir"])
        .arg(&*dir)
        .arg(dir.join("upstream.rs"))
        .output()
        .unwrap();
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
    let out = compile(
        &dir,
        "good",
        &["--extern", &library],
        "
         #[blood::expose(methods = [])] pub type Di<N, E: Clone> = upstream::Graph<N, E>;
         #[blood::expose(methods = [])] pub type Other<N> = upstream::Graph<N, String>;
         #[blood::expose(with = [count(G = &Di), count(G = &Other)])] pub use upstream::count;
         #[blood::expose(with = [lent(G = Di)])] pub use upstream::lent;
         #[blood::expose(with = [costs(G = &Di)])] pub use upstream::costs;",
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let view = Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap());
    let find = |name: &str| view["functions"].find("name", name).clone();
    let graph = Json::parse(
        r#"{"kind": "ref", "mut": false, "to": {"kind": "named", "name": "Di", "of": ["N", "E"]}}"#,
    );
    assert_eq!(find("count_other")["elements"], Json::parse(r#"[{"name": "N", "needs": []}]"#));
    for name in ["count_di", "lent", "costs"] {
        assert_eq!(find(name)["params"].list()[0]["type"], graph, "{name}");
        assert_eq!(
            find(name)["elements"],
            Json::parse(r#"[{"name": "N", "needs": []}, {"name": "E", "needs": ["clone"]}]"#),
            "{name}"
        );
    }
}

/// A crate can give an iterator of a type that it has no path to.
#[test]
fn an_iterator_that_only_its_crate_can_name() {
    let (dir, library) = upstream(
        "mod inside {
             pub struct Weights<'a, N>(pub std::slice::Iter<'a, N>);
             impl<'a, N> Iterator for Weights<'a, N> { type Item = &'a N; fn next(&mut self) -> Option<&'a N> { self.0.next() } }
         }
         pub struct Graph<N>(Vec<N>);
         impl<N> Graph<N> { pub fn weights(&self) -> inside::Weights<'_, N> { inside::Weights(self.0.iter()) } }",
    );
    let source = "#[blood::expose] pub type Graph<N> = upstream::Graph<N>;";
    let out = compile(&dir, "good", &["--extern", &library], source);
    assert!(out.status.success(), "{}", stderr(&out));
    let view = Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap());
    let weights = view["functions"].find("name", "weights");
    assert_eq!(weights["result"]["name"].str(), "Graph.GivenWeights");
    assert_eq!(weights["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(view["functions"].find("name", "next")["owner"].str(), "Graph.GivenWeights");
}

#[test]
fn types_that_a_free_function_cannot_have() {
    let (dir, library) = upstream(
        "pub trait Count { fn count(&self) -> usize; } impl Count for Vec<u8> { fn count(&self) -> usize { self.len() } } pub fn count<G: Count>(all: &G) -> usize { all.count() }",
    );
    for (with, want) in [
        ("count(G = Line), count(G = Line)", "`count` has `Line` twice"),
        ("counts(G = Line)", "the mark is on `count`, and not on `counts`"),
        ("count(G = Line), counts(G = Line)", "the mark is on `count`, and not on `counts`"),
        ("count(G = Line)", "`G` cannot be `Line`: the bounds of `count` do not hold then"),
    ] {
        let source = format!(
            "#[blood::expose] pub type Line<T> = std::collections::VecDeque<T>; #[blood::expose(with = [{with}])] pub use upstream::count;"
        );
        let out = compile(&dir, "bad", &["--extern", &library], &source);
        assert!(!out.status.success() && stderr(&out).contains(want), "{with}: {}", stderr(&out));
    }
}

/// `Num: Takes<'a>` for every `'a` ties nothing to the text. `Kept: Takes<'static>` would keep it.
#[test]
fn a_picked_type_and_a_bound_with_a_lifetime() {
    let source = |with: &str| {
        format!(
            "pub trait Takes<'a> {{ fn take(from: &'a str) -> Self; }}
             #[blood::visible] pub struct Num(u32);
             impl<'a> Takes<'a> for Num {{ fn take(from: &'a str) -> Self {{ Num(from.len() as u32) }} }}
             #[blood::visible] pub struct Kept(&'static str);
             impl Takes<'static> for Kept {{ fn take(from: &'static str) -> Self {{ Kept(from) }} }}
             impl Kept {{ pub fn len(&self) -> usize {{ self.0.len() }} }}
             pub struct Reads<T>(T);
             impl<T> Reads<T> {{ pub fn read<'a, R: Takes<'a>>(&self, from: &'a str) -> R {{ R::take(from) }} }}
             #[blood::expose(with = [{with}])] pub type Reader = Reads<u8>;"
        )
    };
    assert!(names(&view(&source("read(R = Num)"))).iter().any(|name| name == "Reader::read"));
    let out = compile(&fresh_dir("extensions"), "bad", &[], &source("read(R = Kept)"));
    assert!(!out.status.success() && stderr(&out).contains("it has a bound on a lifetime"), "{}", stderr(&out));
}

/// An `impl` for `&'static Store` can keep the store, and Blood lends it for the call.
#[test]
fn a_picked_borrow_and_an_impl_for_some_lifetimes() {
    let of = |lifetime: &str| {
        format!(
            "#[blood::visible] pub struct Store(Vec<u8>);
             pub trait Keep {{ fn keep(self); }}
             impl Keep for &{lifetime} Store {{ fn keep(self) {{}} }}
             pub struct Gen<T>(T);
             impl<T> Gen<T> {{ pub fn hold<K: Keep>(&self, kept: K) {{ kept.keep() }} }}
             #[blood::expose(with = [hold(K = &Store)])] pub type Keeper = Gen<u8>;"
        )
    };
    assert!(names(&view(&of(""))).iter().any(|name| name == "Keeper::hold"));
    refused(&of("'static"), &["`Keeper::hold`", "lifetime"]);
}

/// A result can borrow from a picked type: the borrow has the lifetime that a bound wants for it.
#[test]
fn a_result_that_borrows_from_what_the_mark_picks() {
    let source = |f: &str, with: &str| {
        format!(
            "#[blood::visible] pub struct Store(Vec<u8>);
             #[blood::visible] pub struct Kept<'k>(Vec<&'k [u8]>);
             pub struct Context<'a>(&'a Store);
             pub struct ContextMut<'a>(&'a mut Store);
             impl<'a> From<&'a Store> for Context<'a> {{ fn from(s: &'a Store) -> Self {{ Context(s) }} }}
             impl<'a> From<&'a mut Store> for ContextMut<'a> {{ fn from(s: &'a mut Store) -> Self {{ ContextMut(s) }} }}
             pub trait Lends {{ type Lent; fn lend(self) -> Self::Lent; }}
             impl<'a> Lends for &'a Store {{ type Lent = &'a [u8]; fn lend(self) -> &'a [u8] {{ &self.0 }} }}
             pub struct Gen<T>(T);
             impl<T> Gen<T> {{ {f} }}
             #[blood::expose(with = [{with}])] pub type Memory = Gen<u8>;"
        )
    };
    let borrows = |f: &str, with: &str| {
        let view = view(&source(f, with));
        let functions = view["functions"].list();
        functions.iter().find(|f| f["owner"].str() == "Memory").expect("it crosses")["borrows"].clone()
    };
    let store = Json::parse(r#"[[{"param": 1}]]"#);
    let data = "pub fn data<'a>(&self, of: impl Into<Context<'a>>) -> &'a [u8] { &of.into().0.0 }";
    assert_eq!(borrows(data, "data(of = &Store)"), store);
    let lend = "pub fn lend<L: Lends>(&self, of: L) -> L::Lent { of.lend() }";
    assert_eq!(borrows(lend, "lend(L = &Store)"), store);
    let back = "pub fn back<L: Lends + Copy>(&self, of: L) -> L { of }";
    assert_eq!(borrows(back, "back(L = &Store)"), store);
    // `U` is what the picked type has there.
    let named = "pub fn named<'a, U: 'static>(&self, of: impl Into<With<'a, U>>) -> &'a U { of.into().0 }";
    let with = "pub struct Of<T>(T); pub struct With<'a, T>(&'a T); impl<'a, T> From<&'a Of<T>> for With<'a, T> { fn from(x: &'a Of<T>) -> Self { With(&x.0) } }
        #[blood::expose] pub type OfAny<T> = Of<T>;";
    let of_any = view(&format!("{with} {}", source(named, "named(of = &OfAny)")));
    let named = of_any["functions"].find("name", "named");
    assert_eq!(named["result"], Json::parse(r#"{"kind": "ref", "mut": false, "to": {"kind": "element", "name": "U"}}"#));
    assert_eq!(named["borrows"], store);
    let both = "pub fn both<'a>(&'a self, of: impl Into<Context<'a>>) -> &'a [u8] { &of.into().0.0 }";
    assert_eq!(borrows(both, "both(of = &Store)"), Json::parse(r#"[[{"param": 0}, {"param": 1}]]"#));
    // What the picked borrow is tied to can also be a place that keeps it.
    let keep = "pub fn keep<'a>(&self, to: &mut Kept<'a>, of: impl Into<Context<'a>>) { to.0.push(&of.into().0.0) }";
    let view = view(&source(keep, "keep(of = &Store)"));
    let keeps = &view["functions"].find("name", "keep")["keeps"];
    assert_eq!(*keeps, Json::parse(r#"[{"param": 1, "lifetime": 0, "from": [{"param": 2}]}]"#));

    for (f, with, want) in [
        // Nobody could use the store again.
        ("pub fn two<'a>(&self, to: &'a mut Kept<'a>, of: impl Into<Context<'a>>) { to.0.push(&of.into().0.0) }", "two(of = &Store)", "twice"),
        ("pub fn f(&self, of: impl Into<Context<'static>>) -> &'static [u8] { &of.into().0.0 }", "f(of = &Store)", "lifetime"),
        ("pub fn f<'a: 'static>(&self, of: impl Into<Context<'a>>) -> &'static [u8] { &of.into().0.0 }", "f(of = &Store)", "'static"),
    ] {
        refused(&source(f, with), &["`Memory::", want]);
    }
}

/// A type or a function of the crate itself takes picks as well, and is refused for the same mistakes.
#[test]
fn picks_for_what_is_visible() {
    let common = "pub trait Stage {} impl Stage for u8 {} impl Stage for u16 {}
         #[blood::visible] pub struct Sieve(Vec<u8>); impl Stage for Sieve {} impl Stage for &Sieve {}";
    let of_type = |with: &str| {
        format!("{common} #[blood::visible(with = [{with}])] pub struct Pipe(Vec<u8>); impl Pipe {{ pub fn stage<S: Stage>(&self, _: S) {{}} }}")
    };
    let of_function = |with: &str| format!("{common} #[blood::visible(with = [{with}])] pub fn stage<S: Stage>(_: S) {{}}");
    for (of, owner) in [(&of_type as &dyn Fn(&str) -> String, Json::String("Pipe".into())), (&of_function, Json::Null)] {
        let names = |with: &str| -> Vec<String> {
            let view = view(&of(with));
            view["functions"].list().iter().filter(|f| f["owner"] == owner).map(|f| f["name"].str().into()).collect()
        };
        assert_eq!(names("stage(S = &Sieve)"), ["stage"]);
        assert_eq!(names("stage(S = u8), stage(S = Sieve)"), ["stage_u8", "stage_sieve"]);
        let cases = [
            ("stage(S = Nothing)", "there is no type `Nothing` in this module"),
            ("stage(S = u8), stage(S = u8)", "`stage` has `u8` twice"),
            ("stage(Q = u8)", "`stage` has no type parameter and no argument `Q` with one"),
            ("stage(S = bool)", "`S` cannot be `bool`: the bounds of `stage` do not hold then"),
            ("stage", "`with = [method(T = Type)]`"),
        ];
        for (with, why) in cases {
            refused(&of(with), &[why]);
        }
    }
    refused(&of_type("other(S = u8)"), &["`Pipe` has no method `other` of its own"]);
    refused(&of_function("other(S = u8)"), &["the mark is on `stage`, and not on `other`"]);
    let no_list = ["#[blood::visible(data, with = [f(T = u8)])] pub fn f<T>(_: T) {}", "#[blood::visible(with = [f(T = u8)])] pub trait F {}",
        "#[blood::visible(methods = [f])] pub struct F(Vec<u8>);", "#[blood::visible(with = [])] pub struct F(Vec<u8>);"];
    for source in no_list {
        refused(source, &["`blood::visible` takes no arguments, except"]);
    }
}
