//! What the view says, and what the exposed types of other crates look like in it.

mod common;

use common::json::Json;
use common::*;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Builds the crate in `source` with every output under `dir`, and returns the view.
fn view_of(source: &Path, dir: &Path) -> Json {
    let out = blood_build_in(Path::new(CARGO_BLOOD), source, dir).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    read_view(&dir.join("out"))
}

/// The `path`s of the view's sources, after checking that each names a file with that digest.
fn sources(out: &Path, view: &Json) -> Vec<String> {
    let sources = view["sources"].list().iter().map(|source| {
        let path = source["path"].str().to_string();
        assert!(!path.starts_with('/'), "{path}");
        assert_eq!(source["digest"].str(), digest(&out.join(&path)), "{path}");
        path
    });
    let sources: Vec<String> = sources.collect();
    assert!(sources.is_sorted_by(|a, b| a < b), "not sorted, or one twice: {sources:?}");
    sources
}

/// The reasons of the skipped items.
fn skipped<'a>(view: &'a Json, item: &str) -> &'a str {
    view["skipped"].find("item", item)["reason"].str()
}

fn has_function(view: &Json, symbol: &str) -> bool {
    view["functions"].list().iter().any(|f| f["symbol"].str() == symbol)
}

#[test]
fn digests_are_blake3() {
    let dir = fresh_dir("digest");
    let file = dir.join("file");
    // From the test vectors of BLAKE3 and its paper's `b3sum`.
    fs::write(&file, "").unwrap();
    assert_eq!(digest(&file), "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
    fs::write(&file, "abc").unwrap();
    assert_eq!(digest(&file), "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
}

#[test]
fn view_geom() {
    let dir = built_anew("geom");
    let out = dir.join("out");
    let view = read_view(&out);
    let keys = [
        "schema_version",
        "crate",
        "rustc",
        "target",
        "lib_digest",
        "sources",
        "types",
        "functions",
        "skipped",
    ];
    assert_eq!(view.keys(), keys);
    assert_eq!(view["schema_version"], Json::Number(33));
    assert_eq!(view["crate"].str(), "geom");
    assert!(view["rustc"].str().starts_with("rustc 1.95.0-nightly ("), "{:?}", view["rustc"]);
    assert_eq!(view["lib_digest"].str(), digest(&out.join("libblood_rust.a")));

    let name = view["functions"].find("symbol", "__blood_geom__Polygon__name");
    assert_eq!(name["borrows"], from_parameter(0));
    assert_eq!(name["result"]["kind"].str(), "str");

    assert_eq!(view["skipped"].list().len(), 1);
    assert_eq!(skipped(&view, "Polygon::debug_dump"), "marked `blood::skip`");

    let sources = sources(&out, &view);
    let root = manifest_dir().join("..").canonicalize().unwrap();
    let ends: Vec<_> = sources.iter().map(|s| out.join(s).canonicalize().unwrap()).collect();
    let ends: Vec<_> = ends.iter().map(|s| s.strip_prefix(&root).unwrap().to_str().unwrap()).collect();
    let want = [
        "conformance/Cargo.lock",
        "conformance/Cargo.toml",
        "conformance/geom/Cargo.toml",
        "rust/bridge/src/geom.rs",
    ];
    assert_eq!(ends, want);
}

#[test]
fn expose_plainlib() {
    let dir = fresh_dir("expose");
    let build = blood_build(Path::new(CARGO_BLOOD), "expose", &dir).output().unwrap();
    assert!(build.status.success(), "{}", stderr(&build));
    let out = dir.join("out");
    let view = read_view(&out);

    let bump = view["functions"].find("symbol", "__blood_expose__Counter__bump");
    assert_eq!(bump["owner"].str(), "Counter");
    assert!(has_function(&view, "__blood_expose__add_all"));
    assert_eq!(view["types"].find("name", "Counter")["kind"].str(), "object");
    assert_eq!(view["types"].find("name", "Span")["kind"].str(), "struct");
    let moment = view["types"].find("name", "Moment");
    assert_eq!(moment.keys(), ["name", "kind", "size", "send", "sync"]);
    assert_eq!((moment["kind"].str(), &moment["size"]), ("inline", &Json::Number(16)));

    assert!(has_function(&view, "__blood_expose__Counter__add_all"));
    assert_eq!(
        skipped(&view, "Counter::read_at"),
        "generic: pick its types in the mark, `with = [..]`, or expose it through a free function"
    );
    assert_eq!(view["functions"].find("name", "words")["result"]["kind"].str(), "stream");
    assert_eq!(skipped(&view, "Moment::reset"), "not in the list of `blood::expose`");
    // Those of the box that the driver has made for `impl Read` are no method that somebody has written.
    assert!(has_function(&view, "__blood_expose__Counter__read"));
    let own = view["skipped"].list().iter().filter(|s| !s["item"].str().starts_with("Rust.BoxRead::"));
    assert_eq!(own.count(), 2);
    // What the list leaves out was the user's choice; the rest has to be said.
    let messages = stderr(&build);
    let want = "`Counter::read_at`: generic: pick its types in the mark, `with = [..]`, or expose it through a free function";
    assert!(messages.contains(want), "no {want} in\n{messages}");
    assert!(!messages.contains("reset"), "{messages}");

    let sources = sources(&out, &view);
    let ends: Vec<_> = sources.iter().map(|s| s.rsplit_once("/conformance/").unwrap().1).collect();
    let want = [
        "Cargo.lock",
        "Cargo.toml",
        "expose/Cargo.toml",
        "expose/src/lib.rs",
        "plainlib/Cargo.toml",
        "plainlib/src/lib.rs",
    ];
    assert_eq!(ends, want);

    let run = run_c("expose", &out);
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// A crate from the registry: exposed the same way, and not among the sources. Two of its types borrow from `Rope`.
#[test]
fn expose_ropey() {
    let dir = built_anew("rope");
    let out = dir.join("out");
    let view = read_view(&out);
    let names: Vec<_> = view["functions"].list().iter().map(|f| f["name"].str()).collect();
    let rope = ["from_str", "len_chars", "len_lines", "insert", "char", "bytes", "chars", "lines", "chunks"];
    let slice = ["len_chars", "as_str", "chunks", "get_line"];
    let iterators = ["next", "reversed", "prev", "next", "reversed", "prev", "next", "duplicate", "to_debug"];
    let functions = ["slice", "remove", "text", "slice_text", "next_byte", "oracle_edit"];
    assert_eq!(names, [&rope[..], &slice, &iterators, &functions].concat());
    for (name, kind) in [("Rope", "object"), ("RopeSlice", "inline"), ("Bytes", "object"), ("Edit", "struct")]
    {
        assert_eq!(view["types"].find("name", name)["kind"].str(), kind, "{name}");
    }
    for (symbol, borrows) in [
        ("slice", from_parameter(0)),
        ("RopeSlice__get_line", passed_on(0, 0)),
        ("RopeSlice__as_str", passed_on(0, 0)),
        ("Rope__bytes", from_parameter(0)),
        ("slice_text", Json::Null),
        ("next_byte", Json::Null),
    ] {
        let symbol = format!("__blood_rope__{symbol}");
        assert_eq!(view["functions"].find("symbol", &symbol)["borrows"], borrows, "{symbol}");
    }
    assert_eq!(skipped(&view, "Rope::remove"), "not in the list of `blood::expose`");
    let sources = sources(&out, &view);
    let ends: Vec<_> = sources.iter().map(|s| s.rsplit_once("/conformance/").unwrap().1).collect();
    assert_eq!(ends, ["Cargo.lock", "Cargo.toml", "rope/Cargo.toml", "rope/src/lib.rs"]);
    let run = run_c("rope", &out);
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// A real crate whose results own lists and texts.
#[test]
fn expose_tiktoken() {
    let dir = built("tokenize");
    let out = dir.join("out");
    let view = read_view(&out);
    let named = |name: &str| Json::parse(&format!(r#"{{"kind": "named", "name": "{name}"}}"#));
    let errors = [
        ("encode_ordinary", Json::Null),
        ("decode_bytes", named("DecodeKeyError")),
        ("decode", named("Error")),
        ("cl100k", named("Message")),
        ("oracle_encode", Json::Null),
        // From the `Display` of `DecodeKeyError`.
        ("to_string", Json::Null),
        // From its `Error`.
        ("causes", Json::Null),
        // From its `Debug`.
        ("to_debug", Json::Null),
    ];
    assert_eq!(view["functions"].list().len(), errors.len());
    for (name, error) in errors {
        assert_eq!(view["functions"].find("name", name)["error"], error, "{name}");
    }
    let kinds = ["CoreBPE", "DecodeKeyError", "Error", "Message"]
        .map(|t| view["types"].find("name", t)["kind"].str());
    assert_eq!(kinds, ["object", "struct", "message", "message"]);
    let Json::Number(size) = view["types"].find("name", "CoreBPE")["size"] else { panic!("no size") };
    assert!(size <= 512 * 8, "larger than the storage in tokenize.c: {size}");
    let run = run_c("tokenize", &out);
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// The view as `blood-rustc` leaves it for a crate of one file.
fn compiled(source: &str) -> Json {
    let dir = fresh_dir("compiled");
    let out = compile(&dir, "good", &[], source);
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

/// The wrappers mean the same whatever edition the crate has. Futures need 2018 or later.
#[test]
fn every_edition() {
    let source = r#"
        use std::collections::HashMap;
        #[blood::visible] pub struct Named { pub name: String, pub ids: Vec<usize>, pub next: Option<Box<Named>> }
        #[blood::visible] pub fn named(name: &str, all: &[Named]) -> Result<HashMap<String, Named>, String> { loop {} }
        #[blood::visible] pub fn numbers(from: &[u32]) -> Vec<usize> { loop {} }
        #[blood::visible] pub fn text(x: char, y: Option<&str>) -> String { loop {} }
        #[blood::visible] pub struct Counter { at: u64 }
        impl Counter {
            pub fn new(at: u64) -> Counter { Counter { at: at } }
            pub fn next(&mut self) -> Option<u64> { self.at += 1; Some(self.at) }
        }
    "#;
    let futures = r#"
        #[blood::visible] pub fn show(x: &Counter) -> impl std::future::Future<Output = u64> + Send + 'static { std::future::ready(x.at) }
        #[blood::block_on] pub fn block_on<F: std::future::Future>(_: F) -> F::Output { loop {} }
        #[blood::spawn] pub fn spawn<F: std::future::Future<Output = ()> + Send + 'static>(_: F) {}
    "#;
    let view = |edition: &str, source: &str| {
        let dir = fresh_dir("edition");
        let out = compile(&dir, "good", &[&format!("--edition={edition}")], source);
        assert!(out.status.success(), "{edition}\n{}", stderr(&out));
        let view = Json::parse(&fs::read_to_string(dir.join("libgood.bview.json")).unwrap());
        assert_eq!(view["skipped"], Json::List(vec![]));
        (view["types"].clone(), view["functions"].clone())
    };
    assert_eq!(view("2015", source), view("2024", source));
    let source = format!("{source}{futures}");
    assert_eq!(view("2018", &source), view("2021", &source));
}

/// Every method of these types either crosses or is listed with its reason, and the wrappers compile.
#[test]
fn expose_without_a_list_accounts_for_every_method() {
    let view = compiled(
        "#[blood::expose] pub use std::time::Duration;
         #[blood::expose] pub use std::fs::File;",
    );
    assert_eq!(view["types"].find("name", "Duration")["kind"].str(), "inline");
    assert!(has_function(&view, "__blood_good__Duration__from_millis"));
    assert!(has_function(&view, "__blood_good__Duration__as_millis"));
    assert_eq!(
        skipped(&view, "Duration::from_weeks"),
        "unstable: it needs the feature `duration_constructors`"
    );
    // An `AsRef<Path>` is a text.
    assert!(has_function(&view, "__blood_good__File__open"));
    assert!(skipped(&view, "File::set_permissions").contains("`Permissions`"));
}

/// The methods that follow from the traits of the standard library. A list has to name them, like any other method.
#[test]
fn methods_of_traits_in_the_view() {
    let view = compiled(
        "use std::{cmp::Ordering, fmt, num::ParseIntError, str::FromStr};
         #[blood::visible] #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
         pub struct Name { text: String }
         impl fmt::Display for Name { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.text) } }
         impl FromStr for Name { type Err = ParseIntError; fn from_str(s: &str) -> Result<Name, ParseIntError> { Ok(Name { text: s.into() }) } }
         impl PartialEq<str> for Name { fn eq(&self, other: &str) -> bool { self.text == other } }

         #[blood::visible] pub struct Words<'r, 'h> { by: &'r Name, rest: &'h str }
         impl<'r, 'h> Iterator for Words<'r, 'h> { type Item = &'h str; fn next(&mut self) -> Option<Self::Item> { let _ = self.by; None } }
         #[blood::visible] #[derive(Clone, Copy)] pub struct At<'h> { rest: &'h str }
         impl Iterator for At<'static> { type Item = u8; fn next(&mut self) -> Option<u8> { let _ = self.rest; None } }
         #[blood::visible] #[derive(Clone, Debug, PartialEq, Default)] pub struct Plain { pub x: u8 }
         impl fmt::Display for Plain { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, \"{}\", self.x) } }
         #[blood::visible] pub struct Own { x: u8 }
         impl Own { pub fn next(&mut self) -> u8 { self.x } }
         impl Iterator for Own { type Item = u16; fn next(&mut self) -> Option<u16> { None } }
         pub struct Hidden;
         #[blood::visible] pub struct All { x: u8 }
         impl Iterator for All { type Item = Hidden; fn next(&mut self) -> Option<Hidden> { let _ = self.x; None } }
         #[blood::visible] pub fn turned(by: Ordering) -> Ordering { by.reverse() }",
    );
    let symbols: Vec<_> = view["functions"].list().iter().map(|f| f["symbol"].str()).collect();
    let want = [
        "Name__to_string",
        "Name__duplicate",
        "Name__eq",
        "Name__cmp",
        "Name__hash",
        "Name__default",
        "Name__from_str",
        "Words__next",
        "Plain__to_string",
        "Plain__to_debug",
        "Plain__default",
        "Own__next",
        "turned",
    ];
    assert_eq!(symbols, want.map(|s| format!("__blood_good__{s}")));
    let function = |symbol: &str| view["functions"].find("symbol", &format!("__blood_good__{symbol}"));
    assert_eq!(function("Words__next")["borrows"], passed_on(0, 1));
    assert_eq!(function("Name__hash")["params"].list().len(), 1);
    assert_eq!(function("Name__cmp")["result"]["kind"].str(), "ordering");
    assert_eq!(function("Name__from_str")["error"]["name"].str(), "ParseIntError");
    assert_eq!(function("Own__next")["result"]["kind"].str(), "u8");
    assert_eq!(skipped(&view, "At::next"), "its `impl` holds for some lifetimes only");
    assert!(skipped(&view, "Own::next").starts_with("the type has a method of its own"));
    assert!(skipped(&view, "All::next").contains("`Hidden`"));
}

/// A `&` in a result: of an object, of a text or a list, and of what is plain or `Copy`, which crosses as a copy.
#[test]
fn references_and_options_in_the_view() {
    let view = compiled(
        "#[blood::visible] pub struct Obj { text: String, sizes: Vec<u16> }
         #[blood::visible] pub struct P { pub x: u8 }
         #[blood::visible] #[derive(Clone, Copy)] pub struct Cut<'a>(&'a str);
         #[blood::visible] pub struct Cuts<'a>(Vec<Cut<'a>>);
         impl Obj {
             pub fn me(&self) -> Option<&Obj> { Some(self) }
             pub fn text(&self) -> &String { &self.text }
             pub fn sizes(&self) -> Option<&Vec<u16>> { Some(&self.sizes) }
             pub fn size(&self) -> Option<&u16> { self.sizes.first() }
         }
         impl<'a> Cuts<'a> {
             pub fn me(&self) -> &Cuts<'a> { self }
             pub fn first(&self) -> Option<&Cut<'a>> { self.0.first() }
         }
         #[blood::visible] pub fn plain<'a>(_: &'a Obj, p: Option<&'a str>) -> Result<&'a P, u8> { p.map(|_| &P { x: 1 }).ok_or(1) }
         #[blood::visible] pub fn same<'a>(x: Option<&'a str>) -> Option<&'a str> { x }
         #[blood::visible] pub fn cut<'a>(x: Option<Cut<'a>>) -> &'a str { x.unwrap().0 }",
    );
    let json = |text: &str| Json::parse(text);
    let result = |symbol: &str| {
        let f = view["functions"].find("symbol", &format!("__blood_good__{symbol}"));
        (f["result"].clone(), f["borrows"].clone())
    };
    let option = |of: &str| json(&format!(r#"{{"kind": "option", "of": {of}}}"#));
    let reference =
        |to: &str| format!(r#"{{"kind": "ref", "mut": false, "to": {{"kind": "named", "name": "{to}"}}}}"#);
    assert_eq!(result("Obj__me"), (option(&reference("Obj")), from_parameter(0)));
    assert_eq!(result("Obj__text"), (json(r#"{"kind": "str"}"#), from_parameter(0)));
    let sizes = option(r#"{"kind": "slice", "mut": false, "of": {"kind": "u16"}}"#);
    assert_eq!(result("Obj__sizes"), (sizes, from_parameter(0)));
    assert_eq!(result("Obj__size"), (option(r#"{"kind": "u16"}"#), Json::Null));
    // The `&` itself and what the object borrows.
    assert_eq!(
        result("Cuts__me"),
        (json(&reference("Cuts")), json(r#"[[{"param": 0}], [{"param": 0, "lifetime": 0}]]"#))
    );
    assert_eq!(result("Cuts__first"), (option(r#"{"kind": "named", "name": "Cut"}"#), passed_on(0, 0)));
    assert_eq!(result("plain"), (json(r#"{"kind": "named", "name": "P"}"#), Json::Null));
    assert_eq!(result("same"), (option(r#"{"kind": "str"}"#), from_parameter(0)));
    assert_eq!(result("cut"), (json(r#"{"kind": "str"}"#), passed_on(0, 0)));
}

/// How owned text, lists and errors as text appear.
#[test]
fn owned_results_in_the_view() {
    let view = compiled(
        "#[derive(Debug)] pub struct Fault { code: u8 }
         #[blood::visible] pub struct Report { pub text: String, pub sizes: Option<Vec<f32>> }
         #[blood::visible] pub enum Rejected { Word(String), Empty }
         #[blood::visible] pub fn list() -> Vec<i16> { vec![] }
         #[blood::visible] pub fn sizes() -> Vec<usize> { vec![] }
         #[blood::visible] pub fn report() -> Result<Report, Rejected> { loop {} }
         #[blood::visible] pub fn fault() -> Result<(), Fault> { loop {} }
         #[blood::visible] pub fn fault_again() -> Result<(), Fault> { loop {} }
         #[blood::visible] pub fn text(x: &str) -> Result<&str, &str> { Ok(x) }
         #[blood::visible] pub fn boxed() -> Result<(), Box<dyn std::error::Error + Send>> { Ok(()) }
         #[blood::visible] pub fn io() -> std::io::Result<()> { Ok(()) }
         #[blood::visible] pub fn opaque() -> Result<(), impl std::error::Error> { Ok::<_, std::fmt::Error>(()) }
         #[blood::visible] pub fn projected() -> Result<u8, <u8 as std::str::FromStr>::Err> { \"1\".parse() }",
    );
    let json = |text: &str| Json::parse(text);
    let types = [
        r#"{"name": "Report", "kind": "struct", "fields": [
            {"name": "text", "type": {"kind": "string"}},
            {"name": "sizes", "type": {"kind": "option", "of": {"kind": "vec", "of": {"kind": "f32"}}}}]}"#,
        r#"{"name": "Rejected", "kind": "enum", "variants": [
            {"name": "Word", "fields": [{"name": "0", "type": {"kind": "string"}}]},
            {"name": "Empty", "fields": []}]}"#,
        r#"{"name": "Error", "kind": "message"}"#,
        r#"{"name": "Fault", "kind": "message"}"#,
        r#"{"name": "Message", "kind": "message"}"#,
        r#"{"name": "ParseIntError", "kind": "message"}"#,
    ];
    assert_eq!(view["types"], Json::List(types.map(json).into()));
    let function = |name| view["functions"].find("name", name);
    assert_eq!(function("list")["result"], json(r#"{"kind": "vec", "of": {"kind": "i16"}}"#));
    let errors = [
        ("report", "Rejected"),
        ("fault", "Fault"),
        ("text", "Message"),
        ("boxed", "Message"),
        ("io", "Error"),
        ("opaque", "Message"),
        ("projected", "ParseIntError"),
    ];
    for (name, error) in errors {
        assert_eq!(function(name)["error"], json(&format!(r#"{{"kind": "named", "name": "{error}"}}"#)));
    }
    // The error is a copy. Only the result borrows.
    assert_eq!(function("text")["borrows"], from_parameter(0));
}

/// A type whose parts are all public is data, also when it leads back to itself. An error without a mark is a text.
#[test]
fn recursive_types() {
    let view = compiled(
        "#[blood::visible] pub struct Tree { pub name: u8, pub kids: Vec<Tree> }
         #[blood::visible] pub struct Node { pub kids: Option<Vec<Node>> }
         #[blood::visible] pub enum Expr { One(u8), Two(Box<Expr>, Box<Expr>), All(Vec<(Expr, u8)>) }
         #[blood::visible] pub struct Pair { pub others: Option<Box<[Pair; 2]>>, pub tuple: (u8, u8) }
         #[blood::visible] pub struct Closed { pub kids: Vec<Closed>, hidden: u8 }
         #[derive(Debug)] pub enum ParseError { Bad(u32), Many(Vec<ParseError>) }
         #[derive(Debug)] pub struct Chain { pub next: Option<Box<Chain>> }
         #[blood::visible] pub fn tree() -> Tree { loop {} }
         #[blood::visible] pub fn all(x: &Pair, y: Expr, z: &[Node]) -> u8 { 0 }
         #[blood::visible] pub fn parse() -> Result<u8, ParseError> { loop {} }
         #[blood::visible] pub fn chain() -> Result<u8, Chain> { loop {} }",
    );
    for (name, kind) in [
        ("Tree", "struct"),
        ("Node", "struct"),
        ("Expr", "enum"),
        ("Pair", "struct"),
        ("Closed", "object"),
        ("ParseError", "message"),
        ("Chain", "message"),
    ] {
        assert_eq!(view["types"].find("name", name)["kind"].str(), kind, "{name}");
    }
    let of = r#"{"kind": "named", "name": "Tree"}"#;
    let kids = &view["types"].find("name", "Tree")["fields"].list()[1]["type"];
    assert_eq!(*kids, Json::parse(&format!(r#"{{"kind": "vec", "of": {of}, "flat": false}}"#)));
    let tree = view["functions"].find("name", "tree");
    assert_eq!(tree["result"], Json::parse(&format!(r#"{{"kind": "stream", "of": {of}}}"#)));
    let stream = &view["stream"];
    assert_eq!(
        (stream["release"].str(), stream["stack"].str()),
        ("__blood_good__0release", "__blood_good__0stack")
    );
    assert_eq!(view["types"].find("name", "Tree")["recursive"], Json::Bool(true));
}

/// Types without a mark, that a type marked as `data` reaches, and the same generic type with two arguments.
#[test]
fn data_reaches_its_parts() {
    let view = compiled(
        "#[blood::visible(data)] pub struct Statement { pub all: Vec<List<Expr>>, pub names: List<String> }
         pub struct List<T> { pub items: Vec<T>, pub kind: Kind }
         pub enum Expr { Value(char), In(Box<Expr>, List<Expr>) }
         #[repr(C)] #[derive(Clone, Copy)] pub struct Point { pub x: f32, pub y: f32 }
         #[derive(Hash, PartialEq, Eq)] pub enum Kind { Bare, Quoted(Quote) }
         #[derive(Hash, PartialEq, Eq)] pub struct Quote(pub u8);
         #[blood::visible] pub fn parse() -> Vec<Statement> { loop {} }
         #[blood::visible] pub fn kinds() -> std::collections::HashMap<Kind, Vec<usize>> { loop {} }",
    );
    let names: Vec<_> = view["types"].list().iter().map(|t| t["name"].str()).collect();
    assert_eq!(names, ["Statement", "Expr", "Kind", "Quote", "List_Expr", "List_String"]);
    let expr = r#"{"name": "Expr", "kind": "enum", "variants": [
        {"name": "Value", "fields": [{"name": "0", "type": {"kind": "char"}}]},
        {"name": "In", "fields": [
            {"name": "0", "type": {"kind": "box", "of": {"kind": "named", "name": "Expr"}}},
            {"name": "1", "type": {"kind": "named", "name": "List_Expr"}}]}],
        "stream": true, "recursive": true}"#;
    assert_eq!(*view["types"].find("name", "Expr"), Json::parse(expr));
    // It holds expressions, and is in none of them.
    let Json::Object(statement) = view["types"].find("name", "Statement") else { panic!("no object") };
    assert!(statement.iter().all(|(key, _)| key != "recursive"));
    // Blood has to be able to look it up.
    assert_eq!(view["types"].find("name", "Quote")["key"], Json::Bool(true));
    let kinds = r#"{"kind": "stream", "of": {"kind": "map",
        "key": {"kind": "named", "name": "Kind"},
        "value": {"kind": "vec", "of": {"kind": "usize"}, "flat": true}, "sorted": false}}"#;
    assert_eq!(view["functions"].find("name", "kinds")["result"], Json::parse(kinds));
}

/// A `char`, a tuple and a short array cross as words like any plain value. In a result, a tuple may also hold borrows,
/// each with its own lenders.
#[test]
fn tuples_arrays_and_chars_in_the_view() {
    let view = compiled(
        "use std::{borrow::Cow, collections::HashMap};
         const SIZE: usize = 2 + 2;
         #[blood::visible] pub struct Obj { name: String, sizes: HashMap<String, u64>, copied: Copied }
         #[blood::visible] #[derive(Clone, Copy)] pub struct Copied(u8);
         #[blood::visible] pub struct Cell { pub at: (u32, u32), pub mark: char, pub rgba: [u8; SIZE] }
         #[blood::visible] pub struct Long { pub hash: [u8; 33] }
         #[blood::visible] pub fn plain(a: char, b: (u8, char), c: &[u8; 32], d: Option<(f32, [i16; 2])>, e: &Cell) -> (Cell, [char; 2]) { loop {} }
         #[blood::visible] pub fn owned(x: &str) -> Option<(String, [Vec<u8>; 2])> { loop {} }
         #[blood::visible] pub fn sent(x: (String, u8), y: &[(u8, u8)], z: &[Cell], long: Long) -> [u8; 33] { loop {} }
         #[blood::visible] pub fn cow<'a>(x: &'a str) -> Cow<'a, str> { x.into() }
         #[blood::visible] pub fn cows<'a>(x: &'a str, y: &Obj) -> Vec<Cow<'a, str>> { vec![x.into()] }
         #[blood::visible] pub fn part<'a>(x: &'a Cow<'static, str>, y: &str) -> usize { x.len() }
         #[blood::visible] pub fn split<'a>(x: &'a str, y: &Obj) -> Option<(&'a str, &'a str, usize)> { loop {} }
         #[blood::visible] pub fn two<'a, 'b>(x: &'a str, y: &'b Obj) -> Result<(&'b Obj, (Option<&'a str>, &'static str)), char> { loop {} }
         #[blood::visible] pub struct Entries<'a>(std::collections::hash_map::Iter<'a, String, u64>);
         impl<'a> Iterator for Entries<'a> { type Item = (&'a String, &'a u64); fn next(&mut self) -> Option<Self::Item> { self.0.next() } }
         impl Obj { pub fn text(&self) -> Option<&Cow<'static, str>> { None } pub fn nested(&self) -> &Option<&'static u64> { loop {} } }",
    );
    let function = |name: &str| view["functions"].find("name", name);
    let json = |text: &str| Json::parse(text);
    let tuple = |parts: &[&str]| format!(r#"{{"kind": "tuple", "parts": [{}]}}"#, parts.join(", "));
    let array = |of: &str, len: u8| format!(r#"{{"kind": "array", "of": {{"kind": "{of}"}}, "len": {len}}}"#);
    let kind = |kind: &str| format!(r#"{{"kind": "{kind}"}}"#);
    let named = |name: &str| format!(r#"{{"kind": "named", "name": "{name}"}}"#);
    let option = |of: &str| format!(r#"{{"kind": "option", "of": {of}}}"#);

    let cell = format!(
        r#"{{"name": "Cell", "kind": "struct", "fields": [{{"name": "at", "type": {}}}, {{"name": "mark", "type": {}}}, {{"name": "rgba", "type": {}}}]}}"#,
        tuple(&[&kind("u32"), &kind("u32")]),
        kind("char"),
        array("u8", 4)
    );
    assert_eq!(*view["types"].find("name", "Cell"), json(&cell));
    assert_eq!(view["types"].find("name", "Long")["stream"], Json::Bool(true));
    let parameters: Vec<_> = function("plain")["params"].list().iter().map(|p| p["type"].clone()).collect();
    let reference = |to: &str| format!(r#"{{"kind": "ref", "mut": false, "to": {to}}}"#);
    let want = [
        kind("char"),
        tuple(&[&kind("u8"), &kind("char")]),
        reference(&array("u8", 32)),
        option(&tuple(&[&kind("f32"), &array("i16", 2)])),
        reference(&named("Cell")),
    ];
    assert_eq!(parameters, want.map(|w| json(&w)));
    assert_eq!(function("plain")["result"], json(&tuple(&[&named("Cell"), &array("char", 2)])));
    let bytes = r#"{"kind": "vec", "of": {"kind": "u8"}}"#;
    let two = format!(r#"{{"kind": "array", "of": {bytes}, "len": 2}}"#);
    assert_eq!(function("owned")["result"], json(&option(&tuple(&[&kind("string"), &two]))));
    // Of any size, or a slice that the two languages do not lay out alike.
    let sent = function("sent");
    assert!(sent["params"].list().iter().all(|p| p["type"]["kind"].str() == "stream"), "{sent:?}");
    assert_eq!(sent["result"]["kind"].str(), "stream");

    // What is a copy borrows from nothing.
    assert_eq!(
        (&function("cow")["result"], &function("cow")["borrows"]),
        (&json(&kind("string")), &Json::Null)
    );
    assert_eq!(
        (function("cows")["result"]["kind"].str(), &function("cows")["borrows"]),
        ("stream", &Json::Null)
    );
    assert_eq!(function("part")["params"].list()[0]["type"]["kind"].str(), "stream");
    let borrows = |text: &str| json(text);
    assert_eq!(
        function("split")["result"],
        json(&option(&tuple(&[&kind("str"), &kind("str"), &kind("usize")])))
    );
    assert_eq!(function("split")["borrows"], borrows(r#"[[{"param": 0}], [{"param": 0}]]"#));
    let inner = tuple(&[&option(&kind("str")), &kind("str")]);
    assert_eq!(function("two")["result"], json(&tuple(&[&reference(&named("Obj")), &inner])));
    assert_eq!(function("two")["borrows"], borrows(r#"[[{"param": 1}], [{"param": 0}], []]"#));
    assert_eq!(function("next")["result"], json(&option(&tuple(&[&kind("str"), &kind("u64")]))));
    assert_eq!(function("next")["borrows"], passed_on(0, 0));
    assert_eq!(function("text")["result"], json(&option(&kind("str"))));
    assert_eq!(function("text")["borrows"], from_parameter(0));
    assert_eq!(function("nested")["result"], json(&option(&kind("u64"))));
}

/// Rust's `Duration` is the one of Blood, wherever a scalar can be. In memory the two differ.
#[test]
fn durations_in_the_view() {
    let view = compiled(
        "use std::time::Duration;
         #[blood::visible] pub struct Pause { pub before: Duration, pub times: u32 }
         #[blood::visible] pub struct Plan { pub all: Vec<Duration> }
         #[blood::visible] pub fn twice(of: Duration, more: Option<Duration>, by: &Duration, pause: Pause) -> Duration { loop {} }
         #[blood::visible] pub fn check() -> Result<(Duration, u8), String> { loop {} }
         #[blood::visible] pub fn all(of: &[Duration], pauses: &[Pause]) -> Plan { loop {} }
         #[blood::visible] pub fn each(f: impl Fn(Duration) -> Duration) { loop {} }",
    );
    let function = |name: &str| view["functions"].find("name", name);
    let duration = Json::parse(r#"{"kind": "duration"}"#);
    let twice = function("twice");
    assert_eq!(twice["result"], duration);
    let parameters = twice["params"].list();
    assert_eq!(parameters[0]["type"], duration);
    assert_eq!(parameters[1]["type"]["of"], duration);
    assert_eq!(parameters[2]["type"]["to"], duration);
    assert_eq!(view["types"].find("name", "Pause")["fields"].list()[0]["type"], duration);
    assert_eq!(function("check")["result"]["parts"].list()[0], duration);
    assert!(function("all")["params"].list().iter().all(|p| p["type"]["kind"].str() == "stream"));
    assert_eq!(function("all")["result"]["kind"].str(), "stream");
    let plan = &view["types"].find("name", "Plan")["fields"].list()[0]["type"];
    assert_eq!((plan["kind"].str(), &plan["flat"], &plan["of"]), ("vec", &Json::Bool(false), &duration));
    assert_eq!(function("each")["params"].list()[0]["type"]["params"].list().len(), 1);
}

/// A type whose fields are public looks like data. If it is none, the view says so, and why.
#[test]
fn objects_with_public_fields_in_the_view() {
    let view = compiled(
        "#[blood::visible] pub struct Half { pub name: String, secret: u8 }
         #[blood::visible] pub struct Holds { pub part: Inner }
         #[blood::visible] pub enum Shared { Text(std::sync::Arc<u8>), Nothing }
         #[blood::visible] pub struct Inner { x: u8 }
         #[blood::visible] pub struct Whole { pub x: Vec<String> }",
    );
    for name in ["Half", "Holds", "Shared", "Inner"] {
        assert_eq!(view["types"].find("name", name)["kind"].str(), "object", "{name}");
    }
    assert!(skipped(&view, "Shared").contains("(through `Shared::Text.0`), which is shared"));
    let functions: Vec<_> = (view["functions"].list().iter())
        .map(|f| format!("{}::{}", f["owner"].str(), f["name"].str()))
        .collect();
    let of_fields = [
        "Half::name",
        "Half::set_name",
        "Holds::new",
        "Holds::part",
        "Holds::set_part",
        "Holds::part_mut",
        "Shared::variant",
        "Shared::new_text",
        "Shared::new_nothing",
    ];
    assert_eq!(functions, of_fields, "`Half` has a field that is not public, and no text can be changed in place");
    let items: Vec<_> = view["skipped"].list().iter().map(|s| s["item"].str()).collect();
    // Its variants cross one by one: what is shared there as a copy.
    assert_eq!(items, ["Shared"]);
}

/// The impl for a type that crosses as another one writes that other one.
#[test]
fn lists_of_stand_ins_are_no_blocks() {
    let view = compiled(
        "use std::os::unix::fs::PermissionsExt;
         #[blood::expose(as = Mode)] pub use std::fs::Permissions;
         #[blood::visible] pub struct Mode { pub bits: u32 }
         impl From<&Permissions> for Mode { fn from(x: &Permissions) -> Mode { Mode { bits: x.mode() } } }
         impl From<Mode> for Permissions { fn from(x: Mode) -> Permissions { Permissions::from_mode(x.bits) } }
         #[blood::visible] pub fn all() -> Vec<Permissions> { vec![] }
         #[blood::visible] pub fn modes() -> Vec<Mode> { vec![] }",
    );
    let flat = |name: &str| view["functions"].find("name", name)["result"]["of"]["flat"].clone();
    assert_eq!((flat("modes"), flat("all")), (Json::Bool(true), Json::Bool(false)));
}

/// A `pub type` says which instance of a generic type crosses as another one. The others stay what they are.
#[test]
fn stand_ins_for_one_instance() {
    let view = compiled(
        "#[blood::expose(as = Bits)] pub type Small = std::num::Wrapping<u32>;
         #[blood::visible] #[derive(Clone, Copy, PartialEq, Eq, Hash)] pub struct Bits { pub bits: u32 }
         impl From<&Small> for Bits { fn from(x: &Small) -> Bits { Bits { bits: x.0 } } }
         impl From<Bits> for Small { fn from(x: Bits) -> Small { std::num::Wrapping(x.bits) } }
         #[blood::visible] pub fn one(x: Small) -> Option<std::num::Wrapping<u32>> { Some(x) }
         #[blood::visible] pub fn all(x: Vec<(Small, u8)>) -> Vec<Small> { vec![] }",
    );
    let bits = Json::parse(r#"{"kind": "named", "name": "Bits"}"#);
    let functions = &view["functions"];
    assert_eq!(functions.find("name", "one")["result"]["of"]["of"], bits);
    assert_eq!(functions.find("name", "all")["result"]["of"]["of"], bits);
    assert_eq!(functions.find("name", "all")["result"]["of"]["flat"], Json::Bool(false));
}

/// Blood keeps these names for what it does itself.
#[test]
fn names_that_blood_has_taken() {
    let view = compiled(
        "#[blood::visible] pub struct Gate { open: bool }
         impl Gate { pub fn release(&self) {} pub fn copy(&self, to: &str) {} pub fn clone(&self) -> bool { self.open } }
         #[blood::visible] pub enum Way { On }
         impl Way { pub fn release(&self) {} }
         #[blood::visible] pub fn copy(from: &str) {}",
    );
    let mut all: Vec<_> = view["functions"].list().iter().map(|f| f["name"].str()).collect();
    all.sort();
    assert_eq!(all, ["clone_", "copy_", "copy_", "release", "release_"]);
}

/// Blood has to make room for an object where Rust would, and need not be told where 8 bytes are enough.
#[test]
fn objects_that_need_more_than_eight_bytes_of_alignment() {
    let view = compiled(
        "#[blood::visible] pub struct Small { a: u64 }
         #[repr(align(64))] #[blood::visible] pub struct Page { a: u8 }
         #[cfg(target_arch = \"x86_64\")] #[blood::expose] pub use std::arch::x86_64::__m128i;",
    );
    let about = |name| view["types"].find("name", name);
    assert!(!about("Small").keys().contains(&"align"));
    assert_eq!(about("Page")["align"], Json::Number(64));
    #[cfg(target_arch = "x86_64")]
    assert_eq!(about("__m128i")["align"], Json::Number(16));
}

/// A type that Rust gives and cannot make is no argument, and may be all else.
#[test]
fn stand_ins_that_only_rust_makes() {
    let view = compiled(
        "#[blood::expose(as = Num)] pub use std::time::Instant;
         #[blood::visible] pub struct Num { pub x: u64 }
         impl From<&Instant> for Num { fn from(_: &Instant) -> Num { Num { x: 1 } } }
         #[blood::visible] pub struct Two { pub at: Instant, pub next: Option<Box<Two>> }
         #[blood::visible] pub fn all() -> Vec<Two> { vec![] }
         #[blood::visible] pub fn each(f: impl Fn(Instant)) { f(Instant::now()) }
         #[blood::visible] pub fn take(x: Num) -> Option<Instant> { None }",
    );
    for name in ["all", "each", "take"] {
        view["functions"].find("name", name);
    }
}

/// A struct that is packed crosses as its fields, which are copied and never borrowed.
#[test]
fn packed_structs_as_words() {
    let view = compiled(
        "#[blood::visible] #[repr(C, packed)] pub struct Packed { pub a: u8, pub b: u32 }
         #[blood::visible] pub fn turn(x: Packed, y: &Packed, z: Option<Packed>) -> Packed { x }",
    );
    assert_eq!(view["types"].find("name", "Packed")["kind"].str(), "struct");
    assert_eq!(
        view["functions"].find("name", "turn")["result"],
        Json::parse(r#"{"kind": "named", "name": "Packed"}"#)
    );
}

/// The one lifetime in a result comes from the `i`-th parameter itself.
fn from_parameter(i: usize) -> Json {
    Json::parse(&format!(r#"[[{{"param": {i}}}]]"#))
}

/// The one lifetime in a result is the `n`-th lifetime of the value that the `i`-th parameter passes.
fn passed_on(i: usize, n: usize) -> Json {
    Json::parse(&format!(r#"[[{{"param": {i}, "lifetime": {n}}}]]"#))
}

/// What a type with a lifetime borrows from is the business of each function: `borrows` says it.
#[test]
fn borrowed_types_in_the_view() {
    let view = compiled(
        "use std::cell::{Ref, RefCell};
         #[blood::visible] pub struct Text { t: RefCell<String>, all: String }
         #[blood::visible] #[derive(Clone, Copy)] pub struct Cut<'a>(&'a str);
         #[blood::visible] pub struct Reading<'a>(Ref<'a, String>);
         #[blood::visible] #[derive(Clone, Copy)] pub struct Public<'a> { pub t: &'a str }
         type Alias<'x> = Cut<'x>;
         impl Text {
             pub fn cut(&self) -> Cut<'_> { Cut(&self.all) }
             pub fn hidden(&self) -> Option<Cut> { Some(Cut(&self.all)) }
             pub fn alias(&self) -> Result<Alias<'_>, &'static str> { Ok(Cut(&self.all)) }
             pub fn read(&self) -> Reading<'_> { Reading(self.t.borrow()) }
             pub fn write(&self, t: &str) { *self.t.borrow_mut() = t.into() }
         }
         impl<'z> Cut<'z> {
             pub fn len(&self) -> usize { self.0.len() }
             pub fn part(&self, n: usize) -> Option<Self> { self.0.get(..n).map(Cut) }
             pub fn text(self) -> &'z str { self.0 }
             pub fn public(&self) -> Public<'z> { Public { t: self.0 } }
             pub fn grow(&mut self) {}
         }
         impl Reading<'_> { pub fn text(&self) -> &str { &self.0 } }
         #[blood::visible] pub fn both(x: Cut<'_>, y: &Cut<'_>, z: &Reading<'_>, w: Reading<'_>) -> bool { true }
         #[blood::visible] pub fn copied(x: Cut<'_>) -> String { x.0.into() }",
    );
    let kinds = ["Text", "Cut", "Reading", "Public"].map(|t| view["types"].find("name", t)["kind"].str());
    assert_eq!(kinds, ["object", "inline", "object", "inline"]);
    assert_eq!(view["types"].find("name", "Reading")["drop"].str(), "__blood_good__Reading__drop");
    let functions = view["functions"].list();
    let borrows = functions.iter().map(|f| (f["name"].str(), &f["borrows"]));
    let (lent, passed, none) = (from_parameter(0), passed_on(0, 0), Json::Null);
    let want = [
        ("cut", &lent),
        ("hidden", &lent),
        ("alias", &lent),
        ("read", &lent),
        ("write", &none),
        ("len", &none),
        ("part", &passed),
        ("text", &passed),
        ("public", &passed),
        ("grow", &none),
        ("text", &lent),
        ("new", &lent),
        ("t", &passed),
        ("set_t", &none),
        ("both", &none),
        ("copied", &none),
    ];
    assert_eq!(borrows.collect::<Vec<_>>(), want);
    let part = view["functions"].find("name", "part");
    assert_eq!(part["result"], Json::parse(r#"{"kind": "option", "of": {"kind": "named", "name": "Cut"}}"#));
}

/// Each lifetime of a result has its own sources, and a value hands on what it borrows whichever way it is passed.
#[test]
fn several_lifetimes_in_the_view() {
    let view = compiled(
        "#[blood::visible] pub struct Finder { v: Vec<u8> }
         #[blood::visible] pub struct Hits<'f, 't>(&'f Finder, &'t str);
         #[blood::visible] #[derive(Clone, Copy)] pub struct Hit<'t>(&'t str);
         #[blood::visible] pub struct Parts<'h, 't>(&'h Hits<'t, 't>);
         impl Finder {
             pub fn hits<'f, 't>(&'f self, text: &'t str) -> Hits<'f, 't> { Hits(self, text) }
             pub fn hit<'t>(&self, text: &'t str) -> Option<Hit<'t>> { Some(Hit(text)) }
         }
         impl<'f, 't> Hits<'f, 't> {
             pub fn advance(&mut self) -> Option<Hit<'t>> { Some(Hit(self.1)) }
             pub fn finder_text(&self) -> &'f [u8] { &self.0.v }
             pub fn into_text(self) -> &'t str { self.1 }
             pub fn part<'h>(&'h self) -> &'h str { self.1 }
         }
         impl<'h, 't> Parts<'h, 't> { pub fn first(&self) -> &'h str { self.0.1 } }
         #[blood::visible] pub fn longer<'a>(x: &'a str, y: Hit<'a>) -> &'a str { if x.len() > 1 { x } else { y.0 } }
         #[blood::visible] pub fn swapped<'a, 'b>(x: &'a Finder, y: &'b str) -> Hits<'a, 'b> { Hits(x, y) }
         #[blood::visible] pub fn fixed() -> &'static str { \"\" }
         #[blood::visible] pub fn fixed_hit() -> Option<Hit<'static>> { None }",
    );
    assert_eq!(view["types"].find("name", "Finder").keys(), ["name", "kind", "size", "drop", "send", "sync"]);
    assert_eq!(view["types"].find("name", "Hits")["lifetimes"], Json::Number(2));
    assert_eq!(view["types"].find("name", "Hit")["lifetimes"], Json::Number(1));
    for (name, borrows) in [
        ("hits", r#"[[{"param": 0}], [{"param": 1}]]"#),
        ("hit", r#"[[{"param": 1}]]"#),
        ("advance", r#"[[{"param": 0, "lifetime": 1}]]"#),
        ("finder_text", r#"[[{"param": 0, "lifetime": 0}]]"#),
        ("into_text", r#"[[{"param": 0, "lifetime": 1}]]"#),
        ("part", r#"[[{"param": 0}]]"#),
        // `Parts<'h, 't>` is only a type if `'t` outlives `'h`, so what it borrows for `'t` may come out as `'h`.
        ("first", r#"[[{"param": 0, "lifetime": 0}, {"param": 0, "lifetime": 1}]]"#),
        ("longer", r#"[[{"param": 0}, {"param": 1, "lifetime": 0}]]"#),
        ("swapped", r#"[[{"param": 0}], [{"param": 1}]]"#),
        ("fixed", "[[]]"),
        ("fixed_hit", "[[]]"),
    ] {
        assert_eq!(view["functions"].find("name", name)["borrows"], Json::parse(borrows), "{name}");
    }
}

/// A value can only be copied if it is `Copy` for every lifetime.
#[test]
fn copy_for_static_only_is_an_object() {
    let view = compiled(
        "#[blood::visible] #[derive(Clone)] pub struct S<'a>(&'a str);
         impl Copy for S<'static> {}",
    );
    assert_eq!(view["types"].find("name", "S")["kind"].str(), "object");
}

/// Such an enum is opaque like any other type that may grow, and `Copy` puts its bytes inline.
#[test]
fn non_exhaustive_copy_enum_is_inline() {
    let view = compiled(
        "#[blood::visible] #[derive(Clone, Copy)] #[non_exhaustive] pub enum E { A, B }
         impl E { pub fn is_a(self) -> bool { matches!(self, E::A) } }",
    );
    assert_eq!(view["types"].find("name", "E")["kind"].str(), "inline");
}

/// Everything local that can change the library, wherever it lies.
#[test]
fn sources_of_every_kind() {
    let dir = fresh_dir("sources");
    write_crate(
        &dir,
        "dependency",
        "",
        &[("src/lib.rs", "pub const TEXT: &str = include_str!(\"../../shared text.txt\");")],
    );
    fs::write(dir.join("shared text.txt"), "shared").unwrap();
    // Tells cargo what it reads: one file outside the package and a directory.
    let build_script = r#"fn main() {
        println!("cargo::rerun-if-changed=../schema.txt");
        println!("cargo::rerun-if-changed=data");
        let out = std::env::var("OUT_DIR").unwrap();
        std::fs::write(format!("{out}/generated.rs"), "pub const N: u8 = 1;").unwrap();
    }"#;
    fs::write(dir.join("schema.txt"), "schema").unwrap();
    let krate = write_crate(
        &dir,
        "consumer",
        "dependency = { path = \"../dependency\" }",
        &[
            ("build.rs", build_script),
            ("src/lib.rs", "mod inner; include!(concat!(env!(\"OUT_DIR\"), \"/generated.rs\"));"),
            (
                "src/inner.rs",
                "#[blood::visible] pub fn n() -> usize { dependency::TEXT.len() + crate::N as usize }",
            ),
            ("unused.txt", "not read by anything"),
        ],
    );
    fs::create_dir_all(krate.join("data/deep")).unwrap();
    fs::write(krate.join("data/deep/table.csv"), "1").unwrap();
    fs::create_dir(krate.join(".cargo")).unwrap();
    // Without an override this would make the paths that cargo reports relative.
    fs::write(krate.join(".cargo/config.toml"), "[build]\ndep-info-basedir = \"..\"\n").unwrap();
    // The directory of the view does not exist yet, and one above it is a link.
    fs::create_dir_all(dir.join("real/deeper")).unwrap();
    std::os::unix::fs::symlink("real/deeper", dir.join("link")).unwrap();
    let build = || {
        let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
            .args(["--out"])
            .arg(dir.join("link/out"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        read_view(&dir.join("link/out"))
    };
    let view = build();
    let want = [
        "../../../consumer/.cargo/config.toml",
        "../../../consumer/Cargo.lock",
        "../../../consumer/Cargo.toml",
        "../../../consumer/build.rs",
        "../../../consumer/data/deep/table.csv",
        "../../../consumer/src/inner.rs",
        "../../../consumer/src/lib.rs",
        "../../../dependency/Cargo.toml",
        "../../../dependency/src/lib.rs",
        "../../../schema.txt",
        "../../../shared text.txt",
    ];
    assert_eq!(sources(&dir.join("link/out"), &view), want);

    // An edit shows, and only there.
    let old = view["sources"].find("path", "../../../shared text.txt")["digest"].str().to_string();
    fs::write(dir.join("shared text.txt"), "changed").unwrap();
    assert_ne!(digest(&dir.join("shared text.txt")), old);
    assert_eq!(sources(&dir.join("link/out"), &build()), want);
}

/// Cargo reruns such a script when any file of the package changes, so each of them is a source.
#[test]
fn build_script_that_does_not_say_what_it_reads() {
    let dir = fresh_dir("silent-script");
    let build_script = r#"fn main() { println!("cargo::rustc-env=N={}", include_str!("n.txt")); }"#;
    let files = [
        ("build.rs", build_script),
        ("n.txt", "1"),
        ("read-at-run-time.txt", "2"),
        (".hidden", ""),
        ("src/lib.rs", "#[blood::visible] pub fn n() -> usize { env!(\"N\").len() }"),
    ];
    let krate = write_crate(&dir, "silent", "", &files);
    write_crate(&krate, "nested", "", &[("src/lib.rs", "")]);
    let out = krate.join("rust-out");
    // Built twice: the second time the output is in the package too.
    for _ in 0..2 {
        let run = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
            .arg("--out")
            .arg(&out)
            .env("CARGO_TARGET_DIR", krate.join("target"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", stderr(&run));
        assert_eq!(
            sources(&out, &read_view(&out)),
            [
                "../Cargo.lock",
                "../Cargo.toml",
                "../build.rs",
                "../n.txt",
                "../read-at-run-time.txt",
                "../src/lib.rs"
            ]
        );
    }
}

/// A path dependency can take settings from the root of a workspace that the consumer is not in.
#[test]
fn workspace_of_a_dependency() {
    let dir = fresh_dir("other-workspace");
    fs::create_dir_all(dir.join("other/member/src")).unwrap();
    fs::write(
        dir.join("other/Cargo.toml"),
        "[workspace]\nmembers = [\"member\"]\n[workspace.package]\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("other/member/Cargo.toml"),
        "[package]\nname = \"member\"\nversion = \"0.0.0\"\nedition.workspace = true\n",
    )
    .unwrap();
    fs::write(dir.join("other/member/src/lib.rs"), "").unwrap();
    let krate =
        write_crate(&dir, "consumer", "member = { path = \"../other/member\" }", &[("src/lib.rs", "")]);
    let view = view_of(&krate, &dir);
    let sources = sources(&dir.join("out"), &view);
    assert!(sources.contains(&"../other/Cargo.toml".to_string()), "{sources:?}");
    assert!(sources.contains(&"../other/member/Cargo.toml".to_string()), "{sources:?}");
}

/// A file saved while cargo runs may or may not be in the library. The view must not call it built.
#[test]
fn edit_during_the_build_is_built() {
    let dir = fresh_dir("edit");
    // The script runs when rustc has already read the dependency, and edits it once.
    let script = r#"fn main() {
        println!("cargo::rerun-if-changed=build.rs");
        println!("cargo::rustc-check-cfg=cfg(edited)");
        if dependency::EDITED {
            println!("cargo::rustc-cfg=edited");
        } else {
            std::fs::write("../dependency/src/lib.rs", "pub const EDITED: bool = true;").unwrap();
        }
    }"#;
    write_crate(&dir, "dependency", "", &[("src/lib.rs", "pub const EDITED: bool = false;")]);
    let krate = write_crate(
        &dir,
        "consumer",
        "[build-dependencies]\ndependency = { path = \"../dependency\" }",
        &[("build.rs", script), ("src/lib.rs", "#[cfg(edited)] #[blood::visible] pub fn new() {}")],
    );
    let view = view_of(&krate, &dir);
    assert!(has_function(&view, "__blood_consumer__new"), "{view:?}");
    sources(&dir.join("out"), &view);

    // A script that writes something else at every run never settles.
    let script = r#"fn main() {
        println!("cargo::rerun-if-changed=no-such-file");
        let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
        std::fs::write("src/lib.rs", format!("// {now}")).unwrap();
    }"#;
    let krate = write_crate(&dir, "restless", "", &[("build.rs", script), ("src/lib.rs", "")]);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("src/lib.rs"), "{}", stderr(&out));
    assert!(stderr(&out).contains("changes"), "{}", stderr(&out));
}

/// A text long enough that the compiler keeps it in one piece in the library.
fn text(version: &str) -> String {
    format!("this is {version}, in a text that is too long to be folded into instructions")
}

fn library_holds(out: &Path, text: &str) -> bool {
    let library = out.join("libblood_rust.a");
    let grep = Command::new("grep").args(["-qaF", text]).arg(library).status().unwrap();
    assert!(grep.code().is_some_and(|c| c < 2), "{grep}");
    grep.success()
}

/// Puts an earlier version back as `cp -p` and `mv` do: with the time of that version.
fn restore(file: &Path, content: &str, time: std::time::SystemTime) {
    fs::write(file, content).unwrap();
    fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
}

/// A restored file is older than the library that was built from the edited one. Its content decides.
#[test]
fn restored_file_is_built_again() {
    build_edit_and_restore(&[]);
}

/// Cargo then keeps the build scripts in other directories than what they make.
#[test]
fn restored_file_is_built_again_for_a_target() {
    build_edit_and_restore(&["--target", "x86_64-unknown-linux-gnu"]);
}

fn build_edit_and_restore(options: &[&str]) {
    let dir = fresh_dir("restored");
    // Named by a build script, which cargo judges by time alone.
    let script = r#"fn main() {
            println!("cargo::rerun-if-changed=../named.txt");
            println!("cargo::rerun-if-changed=watched");
            println!("cargo::rustc-env=NAMED={}", std::fs::read_to_string("../named.txt").unwrap());
            println!("cargo::rustc-env=WATCHED={}", std::fs::read_to_string("watched/file.txt").unwrap());
        }"#;
    let own = |version: &str| {
        format!(
            "pub fn own(x: &str) -> bool {{ x == \"own {}\" }}
                 pub fn included(x: &str) -> bool {{ x == include_str!(\"../included.txt\") }}
                 pub fn named(x: &str) -> bool {{ x == env!(\"NAMED\") }}
                 pub fn watched(x: &str) -> bool {{ x == env!(\"WATCHED\") }}",
            text(version)
        )
    };
    let files = [("build.rs", script), ("src/lib.rs", &own("old")), ("included.txt", "")];
    let dependency = write_crate(&dir, "dependency", "", &files);
    fs::create_dir(dependency.join("watched")).unwrap();
    let consumer = "#[blood::visible]
            pub fn any(x: &str) -> bool {
                dependency::own(x) || dependency::included(x) || dependency::named(x) || dependency::watched(x)
            }";
    let krate = write_crate(
        &dir,
        "consumer",
        "dependency = { path = \"../dependency\" }",
        &[("src/lib.rs", consumer)],
    );
    type Content<'a> = &'a dyn Fn(&str) -> String;
    let plain = |kind: &'static str| move |version: &str| format!("{kind} {}", text(version));
    let (included, named, watched) = (plain("included"), plain("named"), plain("watched"));
    let files: [(&str, std::path::PathBuf, Content); 4] = [
        ("own", dependency.join("src/lib.rs"), &own),
        ("included", dependency.join("included.txt"), &included),
        ("named", dir.join("named.txt"), &named),
        ("watched", dependency.join("watched/file.txt"), &watched),
    ];
    files.iter().for_each(|(_, file, content)| fs::write(file, content("old")).unwrap());
    let out = dir.join("out");
    let build = || {
        let run = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).args(options).output().unwrap();
        assert!(run.status.success(), "{}", stderr(&run));
        sources(&out, &read_view(&out));
        stderr(&run)
    };
    build();
    assert!(!build().contains("Compiling"), "nothing changed");
    for (kind, file, content) in files {
        let (old, new) = (format!("{kind} {}", text("old")), format!("{kind} {}", text("new")));
        let time = file.metadata().unwrap().modified().unwrap();
        assert!(library_holds(&out, &old) && !library_holds(&out, &new), "{kind}");
        fs::write(&file, content("new")).unwrap();
        build();
        assert!(library_holds(&out, &new) && !library_holds(&out, &old), "{kind} edited");
        restore(&file, &content("old"), time);
        build();
        assert!(library_holds(&out, &old) && !library_holds(&out, &new), "{kind} restored");
        assert!(!build().contains("Compiling"), "nothing changed since");
    }
}

/// A failed build, or another tool that shares cargo's directory, has run the build script on a file that is
/// gone when the next build starts.
#[test]
fn build_script_run_on_other_files() {
    let dir = fresh_dir("failed-build");
    let script = r#"fn main() {
        println!("cargo::rerun-if-changed=named.txt");
        println!("cargo::rustc-env=NAMED={}", std::fs::read_to_string("named.txt").unwrap());
    }"#;
    let named = "pub fn named(x: &str) -> bool { x == env!(\"NAMED\") }";
    let files = [("build.rs", script), ("named.txt", &text("old")), ("src/lib.rs", named)];
    let dependency = write_crate(&dir, "dependency", "", &files);
    let consumer =
        "#[cfg_attr(blood, blood::visible)] pub fn named(x: &str) -> bool { dependency::named(x) }";
    let krate = write_crate(
        &dir,
        "consumer",
        "dependency = { path = \"../dependency\" }",
        &[("src/lib.rs", consumer)],
    );
    let file = dependency.join("named.txt");
    let plain_cargo = || {
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(["rustc", "--lib", "--release", "--config", "profile.release.panic=\"unwind\""]);
        cargo.env("CARGO_TARGET_DIR", dir.join("target")).env("CARGO_BUILD_BUILD_DIR", dir.join("build"));
        // Otherwise cargo sees another way to build, and runs the script again by itself.
        cargo.env("CARGO_UNSTABLE_CHECKSUM_FRESHNESS", "true").env("RUSTC_WRAPPER", "");
        assert!(cargo.current_dir(&krate).output().unwrap().status.success());
    };
    let failed_build = || {
        fs::write(krate.join("src/lib.rs"), "an error").unwrap();
        let run = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
        assert!(!run.status.success());
        fs::write(krate.join("src/lib.rs"), consumer).unwrap();
    };
    view_of(&krate, &dir);
    let time = file.metadata().unwrap().modified().unwrap();
    for run_script in [&failed_build as &dyn Fn(), &plain_cargo] {
        fs::write(&file, text("new")).unwrap();
        run_script();
        restore(&file, &text("old"), time);
        view_of(&krate, &dir);
        assert!(library_holds(&dir.join("out"), &text("old")));
    }
}

/// A workspace of two crates for Blood, `first` and `second`. Both use `shared`, which has a build script and a
/// program of its own.
fn workspace_that_shares_a_script(dir: &Path) -> std::path::PathBuf {
    let root = dir.join("workspace");
    let script = r#"fn main() {
        println!("cargo::rerun-if-changed=named.txt");
        println!("cargo::rustc-env=NAMED={}", std::fs::read_to_string("named.txt").unwrap());
    }"#;
    let shared = "pub fn named(x: &str) -> bool { x == env!(\"NAMED\") }";
    let consumer = "#[cfg_attr(blood, blood::visible)] pub fn named(x: &str) -> bool { shared::named(x) }";
    let dependency = "[dependencies]\nshared = { path = \"../shared\" }\n";
    type Files<'a> = &'a [(&'a str, &'a str)];
    let members: [(&str, &str, Files); 3] = [
        (
            "shared",
            "",
            &[
                ("build.rs", script),
                ("named.txt", &text("old")),
                ("src/lib.rs", shared),
                ("src/main.rs", "fn main() { println!(\"{}\", env!(\"NAMED\")); }"),
            ],
        ),
        ("first", dependency, &[("src/lib.rs", consumer)]),
        ("second", dependency, &[("src/lib.rs", consumer)]),
    ];
    for (name, dependencies, files) in members {
        fs::create_dir_all(root.join(name).join("src")).unwrap();
        let manifest =
            format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n{dependencies}");
        fs::write(root.join(name).join("Cargo.toml"), manifest).unwrap();
        files.iter().for_each(|(file, text)| fs::write(root.join(name).join(file), text).unwrap());
    }
    let manifest = "[workspace]\nresolver = \"3\"\nmembers = [\"shared\", \"first\", \"second\"]\n";
    fs::write(root.join("Cargo.toml"), manifest).unwrap();
    root
}

/// Builds `package`, and says whether cargo had to compile anything.
fn compiles(workspace: &Path, dir: &Path, package: &str) -> bool {
    let mut build = blood_build_in(Path::new(CARGO_BLOOD), workspace, dir);
    let run = build.args(["-p", package]).output().unwrap();
    assert!(run.status.success(), "{}", stderr(&run));
    stderr(&run).contains("Compiling")
}

/// Running a build script again must not cost the user what `cargo build --release` has made.
#[test]
fn release_files_of_the_user_survive() {
    let dir = fresh_dir("release-files");
    let workspace = workspace_that_shares_a_script(&dir);
    let release = dir.join("target/release");
    let files = [release.join("shared"), release.join("libshared.rlib")];
    let plain_cargo = |command: &str| {
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args([command, "--quiet", "--release"]).current_dir(&workspace).env("RUSTC_WRAPPER", "");
        cargo.env("CARGO_TARGET_DIR", dir.join("target")).env("CARGO_BUILD_BUILD_DIR", dir.join("build"));
        assert!(cargo.output().unwrap().status.success());
    };
    plain_cargo("build");
    let program = fs::read(&files[0]).unwrap();
    for version in ["old", "new"] {
        fs::write(workspace.join("shared/named.txt"), text(version)).unwrap();
        for package in ["first", "second"] {
            compiles(&workspace, &dir, package);
            assert!(library_holds(&dir.join("out"), &text(version)), "{package}, {version}");
            assert!(files.iter().all(|f| f.exists()), "{package}, {version}: {:?}", names(&release));
            assert!(fs::read(&files[0]).unwrap() == program, "{package}, {version}: another program");
        }
    }
}

/// What one of them knows about the last run of the script holds for the other.
#[test]
fn crates_that_share_a_script_do_not_rebuild_each_other() {
    let dir = fresh_dir("shared-script");
    let workspace = workspace_that_shares_a_script(&dir);
    compiles(&workspace, &dir, "first");
    compiles(&workspace, &dir, "second");
    for package in ["first", "second", "first"] {
        assert!(!compiles(&workspace, &dir, package), "nothing changed, but `{package}` is built again");
    }
    // A change still reaches both, also one that only the content shows.
    let file = workspace.join("shared/named.txt");
    let time = file.metadata().unwrap().modified().unwrap();
    for version in ["new", "old"] {
        restore(&file, &text(version), time);
        for package in ["first", "second"] {
            assert!(compiles(&workspace, &dir, package), "{package}, {version}");
            assert!(library_holds(&dir.join("out"), &text(version)), "{package}, {version}");
        }
    }
}

/// If cargo ever changes how it decides whether a script has to run, a stale library must not go unnoticed.
/// Here the script of `consumer` turns the time back that shows the last run of the other one.
#[test]
fn build_script_that_does_not_run_again() {
    let dir = fresh_dir("not-again");
    let script = r#"fn main() { println!("cargo::rerun-if-changed=named.txt"); }"#;
    let files = [("build.rs", script), ("named.txt", ""), ("src/lib.rs", "")];
    write_crate(&dir, "dependency", "", &files);
    let turn_back = r#"fn main() {
        let own = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let runs = own.parent().unwrap().parent().unwrap().read_dir().unwrap().map(|run| run.unwrap().path());
        let output = runs.filter(|r| r.to_str().unwrap().contains("/dependency-")).map(|r| r.join("output"));
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1);
        for output in output.filter(|o| o.exists()) {
            std::fs::File::options().write(true).open(output).unwrap().set_modified(time).unwrap();
        }
    }"#;
    let line = "dependency = { path = \"../dependency\" }";
    let krate = write_crate(
        &dir,
        "consumer",
        &format!("{line}\n[build-dependencies]\n{line}"),
        &[("build.rs", turn_back), ("src/lib.rs", "")],
    );
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    assert!(!out.status.success(), "a stale library was published");
    let message = stderr(&out);
    assert!(message.contains("dependency/Cargo.toml") && message.contains("cargo clean"), "{message}");
    assert!(!dir.join("out").exists());
}

/// Cargo judges such a script by the times of all files in its package.
#[test]
fn restored_file_of_a_script_that_does_not_say_what_it_reads() {
    let dir = fresh_dir("silent-restored");
    let script =
        r#"fn main() { println!("cargo::rustc-env=N={}", std::fs::read_to_string("n.txt").unwrap()); }"#;
    let own = "#[blood::visible] pub fn n(x: &str) -> bool { x == env!(\"N\") }";
    let files = [("build.rs", script), ("n.txt", &*text("old")), ("src/lib.rs", own)];
    let krate = write_crate(&dir, "silent", "", &files);
    let file = krate.join("n.txt");
    let time = file.metadata().unwrap().modified().unwrap();
    view_of(&krate, &dir);
    for version in ["new", "old"] {
        restore(&file, &text(version), time);
        view_of(&krate, &dir);
        assert!(library_holds(&dir.join("out"), &text(version)), "{version}");
    }
}

/// The file is the same before and after the build, but rustc has read something else in between.
#[test]
fn edit_that_is_taken_back_during_the_build() {
    let dir = fresh_dir("taken-back");
    let own = |version: &str| format!("pub fn own(x: &str) -> bool {{ x == \"{}\" }}", text(version));
    // In one step, as another rustc may read the file at this moment: cargo builds the dependency for the script, too.
    let replace = |file: &str, version: &str| {
        format!(
            "let whole = format!(\"../{{}}.rs\", std::process::id());
             std::fs::write(&whole, {:?}).unwrap();
             std::fs::rename(&whole, {file:?}).unwrap();",
            own(version)
        )
    };
    // Runs before its package is compiled, ..
    let edit = format!(
        "fn main() {{
             println!(\"cargo::rerun-if-changed=go.txt\");
             if std::fs::exists(\"../marker\").unwrap() {{
                 {}
             }}
         }}",
        replace("src/lib.rs", "new")
    );
    // .. and this one after it.
    let take_back = format!(
        "fn main() {{
             println!(\"cargo::rerun-if-changed=build.rs\");
             dependency::own(\"\");
             if std::fs::exists(\"../marker\").unwrap() {{
                 {}
                 std::fs::remove_file(\"../marker\").unwrap();
             }}
         }}",
        replace("../dependency/src/lib.rs", "old")
    );
    let files = [("build.rs", &*edit), ("go.txt", "1"), ("src/lib.rs", &own("old"))];
    let dependency = write_crate(&dir, "dependency", "", &files);
    let line = "dependency = { path = \"../dependency\" }";
    let krate = write_crate(
        &dir,
        "consumer",
        &format!("{line}\n[build-dependencies]\n{line}"),
        &[
            ("build.rs", &take_back),
            ("src/lib.rs", "#[blood::visible] pub fn own(x: &str) -> bool { dependency::own(x) }"),
        ],
    );
    view_of(&krate, &dir);
    fs::write(dir.join("marker"), "").unwrap();
    fs::write(dependency.join("go.txt"), "2").unwrap();
    view_of(&krate, &dir);
    assert!(!dir.join("marker").exists(), "the edit has not happened");
    assert_eq!(fs::read_to_string(dependency.join("src/lib.rs")).unwrap(), own("old"));
    let out = dir.join("out");
    assert!(library_holds(&out, &text("old")) && !library_holds(&out, &text("new")));
}

/// The lock file is a source like the others: a change during the build is built, too.
#[test]
fn lock_file_edited_during_the_build() {
    let dir = fresh_dir("lock");
    let script = r##"fn main() {
        println!("cargo::rerun-if-changed=edit.txt");
        if std::fs::read_to_string("edit.txt").unwrap() == "yes" {
            let lock = std::fs::read_to_string("Cargo.lock").unwrap();
            std::fs::write("Cargo.lock", lock + "# edited\n").unwrap();
        }
    }"##;
    let files = [("build.rs", script), ("edit.txt", "no"), ("src/lib.rs", "")];
    let krate = write_crate(&dir, "locked", "", &files);
    view_of(&krate, &dir);
    fs::write(krate.join("edit.txt"), "yes").unwrap();
    let view = view_of(&krate, &dir);
    sources(&dir.join("out"), &view);
    // Cargo writes the file as it wants it when it runs again, so this shows that it did.
    let lock = fs::read_to_string(krate.join("Cargo.lock")).unwrap();
    assert!(!lock.contains("# edited"), "{lock}");
}

/// A clock that was wrong once is no reason to build forever, or to blame the file.
#[test]
fn source_from_the_future() {
    let dir = fresh_dir("future");
    let krate =
        write_crate(&dir, "future", "", &[("src/lib.rs", "#[blood::visible] pub fn one() -> u8 { 1 }")]);
    let file = krate.join("src/lib.rs");
    let time = std::time::SystemTime::now() + std::time::Duration::from_secs(1_000_000);
    restore(&file, &fs::read_to_string(&file).unwrap(), time);
    sources(&dir.join("out"), &view_of(&krate, &dir));
    let again = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    assert!(again.status.success() && !stderr(&again).contains("Compiling"), "{}", stderr(&again));
}

/// Cargo's metadata may hold any key a second time, inside the user's own table.
#[test]
fn metadata_of_the_user() {
    let dir = fresh_dir("metadata");
    let krate = write_crate(&dir, "tables", "", &[("src/lib.rs", "")]);
    let manifest = fs::read_to_string(krate.join("Cargo.toml")).unwrap();
    let table =
        "[package.metadata.x]\nworkspace_root = \"/nonexistent\"\ntarget_directory = \"/nonexistent\"\n";
    fs::write(krate.join("Cargo.toml"), manifest + table).unwrap();
    let view = view_of(&krate, &dir);
    let sources = sources(&dir.join("out"), &view);
    assert_eq!(sources, ["../tables/Cargo.lock", "../tables/Cargo.toml", "../tables/src/lib.rs"]);
}

/// Everything there counts as generated, so nothing would be left to compare.
#[test]
fn target_directory_that_holds_the_sources() {
    let dir = fresh_dir("target-is-crate");
    let krate = write_crate(&dir, "inside", "", &[("src/lib.rs", "")]);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
        .env("CARGO_TARGET_DIR", &krate)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let message = stderr(&out);
    assert!(message.contains("inside/Cargo.toml") && message.contains("target directory"), "{message}");
    assert!(!dir.join("out").exists());
}

#[test]
fn included_configuration_is_a_source() {
    let dir = fresh_dir("config-include");
    let krate = write_crate(&dir, "configured", "", &[("src/lib.rs", "")]);
    fs::create_dir(krate.join(".cargo")).unwrap();
    let write = |file: &str, text: &str| fs::write(krate.join(".cargo").join(file), text).unwrap();
    write(
        "config.toml",
        "include = [\"first.toml\", { path = 'second.toml', optional = true }, { path = \"none.toml\", optional = true }]\n",
    );
    write("first.toml", "include = [\"../deeper.toml\"]\n");
    write("second.toml", "");
    fs::write(krate.join("deeper.toml"), "").unwrap();
    let view = view_of(&krate, &dir);
    let sources = sources(&dir.join("out"), &view);
    let want = [
        "../configured/.cargo/config.toml",
        "../configured/.cargo/first.toml",
        "../configured/.cargo/second.toml",
        "../configured/Cargo.lock",
        "../configured/Cargo.toml",
        "../configured/deeper.toml",
        "../configured/src/lib.rs",
    ];
    assert_eq!(sources, want);
}

#[test]
fn source_whose_name_is_not_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let dir = fresh_dir("not-utf8");
    let script = r#"fn main() { println!("cargo::rerun-if-changed=data"); }"#;
    let krate = write_crate(&dir, "named", "", &[("build.rs", script), ("src/lib.rs", "")]);
    fs::create_dir(krate.join("data")).unwrap();
    fs::write(krate.join("data").join(std::ffi::OsStr::from_bytes(b"\xff")), "").unwrap();
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("the name of a source file is not UTF-8"), "{}", stderr(&out));
}

/// Such methods are public for the crate's own macros and tests, not for its users.
#[test]
fn hidden_methods_are_skipped_unless_listed() {
    let hidden = "the crate hides it from its documentation: `methods = [.., name]` has it beside the others";
    let dir = fresh_dir("hidden");
    write_crate(
        &dir,
        "library",
        "",
        &[(
            "src/lib.rs",
            "pub struct T(u8);
             impl T { pub fn a(&self) {} #[doc(hidden)] pub fn b(&self) {} pub unsafe fn d(&self) {} }
             #[doc(hidden)] impl T { pub fn c(&self) {} }",
        )],
    );
    let library = "library = { path = \"../library\" }";
    let all = "#[blood::expose] pub use library::T;";
    let view = view_of(&write_crate(&dir, "all", library, &[("src/lib.rs", all)]), &dir);
    assert_eq!(view["functions"].list().len(), 1);
    assert_eq!((skipped(&view, "T::b"), skipped(&view, "T::c")), (hidden, hidden));
    assert!(skipped(&view, "T::d").starts_with("unsafe to call"), "{}", skipped(&view, "T::d"));
    let beside = "#[blood::expose(methods = [.., b, d])] pub use library::T;";
    let view = view_of(&write_crate(&dir, "beside", library, &[("src/lib.rs", beside)]), &dir);
    let names: Vec<_> = view["functions"].list().iter().map(|f| f["name"].str()).collect();
    assert_eq!((names, skipped(&view, "T::c")), (vec!["a", "b", "d"], hidden));
    assert_eq!(view["functions"].find("name", "d")["unsafe"], Json::parse("true"));
    let listed = "#[blood::expose(methods = [b])] pub use library::T;";
    let view = view_of(&write_crate(&dir, "listed", library, &[("src/lib.rs", listed)]), &dir);
    assert!(has_function(&view, "__blood_listed__T__b"));
}

/// Blood and the linker have no names with other letters, so each of those is its number.
#[test]
fn names_with_other_letters() {
    let view = compiled("#[blood::visible] pub struct Größe { v: Vec<u8> } impl Größe { pub fn über(&self, maß: u8) {} }");
    assert!(has_function(&view, "__blood_good__Gr_f6_df_e__ufc_ber"));
    let function = view["functions"].find("name", "ufc_ber");
    assert_eq!((function["owner"].str(), function["params"].list()[1]["name"].str()), ("Gr_f6_df_e", "ma_df"));
}

/// No constant is left out without a word, of the type or of a trait that the mark names.
#[test]
fn every_constant_is_there_or_skipped() {
    let view = compiled(
        "pub struct Hidden;
         pub trait Mark { const MARK: u8; const SIGN: Hidden; }
         impl Mark for std::sync::Once { const MARK: u8 = 1; const SIGN: Hidden = Hidden; }
         #[blood::expose(traits = [Mark])] pub use std::sync::Once;
         #[blood::expose(methods = [as_millis, MAX])] pub use std::time::Duration;",
    );
    assert!(has_function(&view, "__blood_good__Once__MARK"));
    assert!(skipped(&view, "Once::SIGN").contains("its type `Hidden`"), "{}", skipped(&view, "Once::SIGN"));
    assert!(has_function(&view, "__blood_good__Duration__MAX"));
    assert!(skipped(&view, "Duration::ZERO").contains("not in the list"), "{}", skipped(&view, "Duration::ZERO"));
}

/// Looking at a type that turns out to be no data leaves nothing behind for the wrappers or for Blood.
#[test]
fn what_is_no_data_leaves_nothing() {
    let view = compiled(
        "use std::collections::HashSet;
         #[blood::visible] pub struct Hidden { x: u8 }
         #[blood::visible] pub struct Table { pub rows: Rows, pub marks: HashSet<Mark>, pub hidden: Hidden }
         #[blood::visible] pub struct Marks { pub all: HashSet<Mark>, pub weights: HashSet<Weight> }
         #[blood::visible] #[derive(Hash, PartialEq, Eq)] pub struct Mark(pub Vec<u8>);
         #[blood::visible] pub struct Weight { pub mark: Mark, pub grams: Option<[u8; 2]> }
         impl std::hash::Hash for Weight { fn hash<H: std::hash::Hasher>(&self, _: &mut H) {} }
         impl PartialEq for Weight { fn eq(&self, _: &Weight) -> bool { true } }
         impl Eq for Weight {}
         pub struct Rows(pub Vec<(u8, Hidden)>);
         impl<'a> IntoIterator for &'a Rows {
             type Item = (&'a u8, &'a Hidden);
             type IntoIter = std::vec::IntoIter<Self::Item>;
             fn into_iter(self) -> Self::IntoIter { loop {} }
         }
         impl FromIterator<(u8, Hidden)> for Rows {
             fn from_iter<T: IntoIterator<Item = (u8, Hidden)>>(_: T) -> Rows { loop {} }
         }
         #[blood::visible] pub fn weights() -> Vec<Weight> { loop {} }",
    );
    assert_eq!(view["types"].find("name", "Table")["kind"].str(), "object");
    assert_eq!(view["types"].find("name", "Marks")["kind"].str(), "object");
    // Blood could not look an array inside of an `Option` up.
    assert!(!view["types"].find("name", "Weight").keys().contains(&"key"));
}

/// Blood makes a variant of an enum that is an object where everybody in Rust could.
#[test]
fn variants_that_can_be_made() {
    let view = compiled(
        "#[blood::visible] pub struct Obj(Vec<u8>);
         #[blood::visible] pub enum Open<'a> { Nothing, OneObj(Obj), Two { left: &'a str, right: u8 }, #[non_exhaustive] More(Obj), #[doc(hidden)] Inner(Obj) }
         #[blood::visible] pub enum Ends { Of(Obj) }
         impl Drop for Ends { fn drop(&mut self) {} }
         #[blood::visible] pub enum Own { Of(Obj) }
         impl Own { pub fn new_of(x: u8) -> Own { Own::Of(Obj(vec![x])) } }",
    );
    let made = |of: &str| -> Vec<String> {
        let all = view["functions"].list().iter().filter(|f| f["owner"] == Json::String(of.into()));
        all.map(|f| f["name"].str().to_string()).filter(|name| name.starts_with("new_")).collect()
    };
    assert_eq!(made("Open"), ["new_nothing", "new_one_obj", "new_two"]);
    assert!(made("Ends").is_empty());
    let why = view["skipped"].find("item", "Ends::variant")["reason"].str();
    assert!(why.contains("nothing can be moved out of it"), "{why}");
    let own = view["functions"].list().iter().find(|f| f["name"].str() == "new_of").unwrap();
    assert_eq!(own["params"].list().len(), 1);
    assert_eq!(own["params"].list()[0]["type"], Json::parse(r#"{"kind": "u8"}"#));
}
