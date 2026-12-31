//! A generic type crosses under a `pub type` that gives all its parameters.

mod common;

use common::json::Json;
use common::*;

fn view(source: &str) -> Json {
    let dir = fresh_dir("alias");
    let out = compile(&dir, "good", &[], source);
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

fn refused(source: &str, want: &[&str]) {
    let out = compile(&fresh_dir("alias"), "bad", &[], source);
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

/// `Owner::name` of each function, sorted.
fn functions(view: &Json) -> Vec<String> {
    let mut all: Vec<_> = (view["functions"].list().iter())
        .map(|f| match &f["owner"] {
            Json::Null => f["name"].str().to_string(),
            owner => format!("{}::{}", owner.str(), f["name"].str()),
        })
        .collect();
    all.sort();
    all
}

#[test]
fn maps_and_their_iterators() {
    let view = view(
        "use std::collections::{BTreeMap, btree_map};
         #[blood::expose(methods = [new, len, clear, keys, duplicate, eq])] pub type Counts = BTreeMap<String, u64>;
         #[blood::expose] pub type Names<'a> = btree_map::Keys<'a, String, u64>;
         #[blood::visible] pub fn get(counts: &Counts, name: &str) -> Option<u64> { counts.get(name).copied() }
         #[blood::visible] pub fn same(counts: &BTreeMap<String, u64>) -> usize { counts.len() }",
    );
    let names =
        ["Counts::clear", "Counts::duplicate", "Counts::eq", "Counts::keys", "Counts::len", "Counts::new"];
    let of_names = ["Names::duplicate", "Names::next", "get", "same"];
    assert_eq!(functions(&view), [&names[..], &of_names].concat());
    let types = view["types"].list();
    assert_eq!((types.len(), types[0]["kind"].str(), types[1]["kind"].str()), (2, "object", "object"));
    let find = |name: &str| view["functions"].find("name", name).clone();
    // The keys borrow the map, and each key what the iterator borrows, not the iterator.
    assert_eq!(find("keys")["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(find("next")["borrows"], Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    assert_eq!(find("next")["result"], Json::parse(r#"{"kind": "option", "of": {"kind": "str"}}"#));
}

/// A `&` of a borrow gives the borrow itself, which outlives the iterator and the set that it was found in.
#[test]
fn borrows_in_a_collection() {
    let view = view(
        "use std::collections::{BTreeSet, btree_set};
         #[blood::expose(methods = [iter])] pub type Words<'t> = BTreeSet<&'t str>;
         #[blood::expose] pub type Each<'a, 't> = btree_set::Iter<'a, &'t str>;
         #[blood::visible] pub fn words(text: &str) -> Words<'_> { text.split(' ').collect() }",
    );
    let borrows = |name| view["functions"].find("name", name)["borrows"].clone();
    assert_eq!(view["types"].find("name", "Each")["lifetimes"], Json::Number(2));
    assert_eq!(borrows("words"), Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(borrows("iter"), Json::parse(r#"[[{"param": 0}], [{"param": 0, "lifetime": 0}]]"#));
    assert_eq!(borrows("next"), Json::parse(r#"[[{"param": 0, "lifetime": 1}]]"#));
    refused(
        "#[blood::expose(methods = [])] pub type Words<'t> = std::collections::BTreeSet<&'t str>;
         #[blood::visible] pub fn add<'t>(words: &mut Words<'t>, word: &'t str) { words.insert(word); }",
        &["`add`", "links `words` and `word`"],
    );
}

/// An `impl` counts if it is for these parameters, and for every lifetime.
#[test]
fn impls_that_hold() {
    let source = "
        pub struct Of<T>(T);
        impl<T> Of<T> { pub fn all(&self) -> u8 { 0 } }
        impl<T: Copy> Of<T> { pub fn if_copy(&self) -> T { self.0 } }
        impl Of<u8> { pub fn of_u8(&self) -> u8 { 0 } }
        impl Of<&'static str> { pub fn fixed(&self) -> &'static str { self.0 } }
        impl<T: 'static> Of<T> { pub fn forever(&self) -> u8 { 0 } }
        impl<T: Clone> Clone for Of<T> { fn clone(&self) -> Self { Of(self.0.clone()) } }
        impl PartialEq for Of<&'static str> { fn eq(&self, _: &Self) -> bool { true } }
        pub struct No;
        #[blood::expose] pub type Byte = Of<u8>;
        #[blood::expose] pub type Text<'a> = Of<&'a str>;
        #[blood::expose] pub type Nothing = Of<No>;";
    let view = view(source);
    let all = [
        "Byte::all",
        "Byte::duplicate",
        "Byte::forever",
        "Byte::if_copy",
        "Byte::of_u8",
        "Nothing::all",
        "Nothing::forever",
        "Text::all",
        "Text::duplicate",
        "Text::if_copy",
    ];
    assert_eq!(functions(&view), all);
    let why = |item: &str| view["skipped"].find("item", item)["reason"].str().to_string();
    for item in ["Text::fixed", "Text::forever", "Text::eq"] {
        assert!(why(item).contains("some lifetimes only"), "{item}: {}", why(item));
    }
}

#[test]
fn plain_generic_types() {
    let view = view(
        "#[repr(C)] pub struct Pair<T> { pub a: T, pub b: T }
         #[blood::expose] pub type Bytes = Pair<u8>;
         #[blood::expose] pub type Longs = Pair<u64>;
         #[blood::visible] pub fn sum(all: &[Longs], one: Bytes) -> Pair<u64> { loop {} }",
    );
    let kinds: Vec<_> = view["types"].list().iter().map(|t| (t["name"].str(), t["kind"].str())).collect();
    assert_eq!(kinds, [("Bytes", "struct"), ("Longs", "struct")]);
}

#[test]
fn aliases_that_cannot_be_exposed() {
    refused("#[blood::expose] pub type All<T> = std::collections::BTreeSet<T>;", &["`All`", "parameters"]);
    refused("#[blood::expose] pub type Byte = u8;", &["`Byte`", "struct or enum"]);
    refused("#[blood::expose] pub type Bytes = Vec<u8>;", &["`Bytes`", "crosses", "as it is"]);
    refused("#[blood::expose] pub type Name = String;", &["`Name`", "crosses", "as it is"]);
    let set = "std::collections::BTreeSet<String>";
    let twice = format!("#[blood::expose] pub type A = {set}; #[blood::expose] pub type B = {set};");
    refused(&twice, &["`B`", "already", "`A`"]);
    for of in ["std::slice::IterMut<'a, u8>", "std::vec::IntoIter<&'a mut u8>"] {
        refused(&format!("#[blood::expose] pub type Walk<'a> = {of};"), &["`Walk`", "`&mut`"]);
    }
    refused(
        "#[blood::visible] pub fn f(x: &std::collections::BTreeSet<u8>) {}",
        &["`x`", "generic", "#[blood::expose] pub type"],
    );
    refused(
        "#[blood::expose(methods = [reserve])] pub type Set = std::collections::HashSet<f64>;",
        &["`Set`", "no public method `reserve`"],
    );
    refused("pub struct S { v: u8 } #[blood::expose] pub type T = S;", &["`T`", "blood::visible"]);
}
