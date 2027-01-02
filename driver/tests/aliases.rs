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
    let of_names =
        ["Names::default", "Names::duplicate", "Names::next", "Names::to_debug", "get", "same"];
    assert_eq!(functions(&view), [&names[..], &of_names].concat());
    let types = view["types"].list();
    assert_eq!((types.len(), types[0]["kind"].str(), types[1]["kind"].str()), (2, "object", "object"));
    let find = |name: &str| view["functions"].find("name", name).clone();
    // The keys borrow the map, and each key what the iterator borrows, not the iterator.
    assert_eq!(find("keys")["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(find("next")["borrows"], Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    assert_eq!(find("next")["result"], Json::parse(r#"{"kind": "option", "of": {"kind": "str"}}"#));
    // The keys of no map borrow nothing.
    assert_eq!(find("default")["borrows"], Json::parse("[[]]"));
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
    // The set keeps the text, so Blood keeps its owner for the set.
    let view = self::view(
        "#[blood::expose(methods = [insert])] pub type Words<'t> = std::collections::BTreeSet<&'t str>;
         #[blood::visible] pub fn add<'t>(words: &mut Words<'t>, word: &'t str) { words.insert(word); }",
    );
    let keeps = Json::parse(r#"[{"param": 0, "lifetime": 0, "from": [{"param": 1}]}]"#);
    for name in ["add", "insert"] {
        assert_eq!(view["functions"].find("name", name)["keeps"], keeps, "{name}");
    }
    // Two lists can share this one, and Blood would know about one of them only.
    refused(
        "#[blood::expose(methods = [])] pub type Words<'t> = std::rc::Rc<std::cell::RefCell<Vec<&'t str>>>;
         #[blood::visible] pub fn add<'t>(words: &mut Words<'t>, word: &'t str) { words.borrow_mut().push(word); }",
        &["`add`", "links `words` and `word`"],
    );
}

/// The way out for `impl Iterator`, which has no name: a trait object, whose type can have one.
#[test]
fn iterators_without_a_name() {
    let view = view(
        "#[blood::expose] pub type Longer<'a> = Box<dyn Iterator<Item = &'a str> + 'a>;
         #[blood::visible] pub fn longer(text: &str, than: usize) -> Longer<'_> {
             Box::new(text.split(' ').filter(move |w| w.len() > than))
         }",
    );
    let of_longer: Vec<_> = functions(&view);
    assert!(of_longer.contains(&"Longer::next".into()), "{of_longer:?} {:?}", view["skipped"]);
    let borrows = |name| view["functions"].find("name", name)["borrows"].clone();
    assert_eq!(borrows("longer"), Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(borrows("next"), Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    // Without one of the crate's, the driver makes a name.
    let view = self::view(
        "#[blood::visible] pub fn words(text: &str) -> impl Iterator<Item = &str> { text.split(' ') }
         #[blood::visible] pub fn back(text: &str) -> std::iter::Rev<std::str::Chars<'_>> { text.chars().rev() }",
    );
    let all: Vec<_> = functions(&view);
    for name in ["Rust.GivenWords::next", "Rust.GivenBack::next"] {
        assert!(all.contains(&name.into()), "no {name} in {all:?}");
    }
    let borrows = |name| view["functions"].find("name", name)["borrows"].clone();
    assert_eq!(borrows("words"), Json::parse(r#"[[{"param": 0}]]"#));
    refused(
        "#[blood::expose] pub type Bytes<'a> = Box<dyn Iterator<Item = &'a mut u8> + 'a>;
         #[blood::visible] pub fn f(bytes: &mut [u8]) -> Bytes<'_> { Box::new(bytes.iter_mut()) }",
        &["`f`", "`&mut`"],
    );
}

/// What an object lends through `&mut` is lent to one. Blood keeps the object from being read meanwhile, so a type
/// may count on it, whether it holds the `&mut` itself or gives out parts of it.
#[test]
fn borrows_from_a_mutable_object() {
    let view = view(
        "#[blood::visible] pub struct Tree { name: std::cell::RefCell<String>, kids: Vec<Tree> }
         #[blood::expose] pub type Drained<'a> = std::vec::Drain<'a, Tree>;
         #[blood::visible] pub struct Pen<'a> { tree: &'a mut Tree }
         #[blood::visible] #[derive(Clone, Copy)] pub struct Part<'a>(&'a str);
         impl Tree {
             pub fn drain(&mut self) -> Drained<'_> { self.kids.drain(..) }
             pub fn name_mut(&mut self) -> &str { self.name.get_mut() }
             pub fn first(&mut self) -> Option<&Tree> { self.kids.first() }
             pub fn part(&mut self) -> Option<Part<'_>> { Some(Part(self.name.get_mut())) }
             pub fn pen(&mut self) -> Pen<'_> { Pen { tree: self } }
             pub fn kid(&mut self, i: usize) -> Option<&mut Tree> { self.kids.get_mut(i) }
         }
         impl<'a> Pen<'a> {
             pub fn name(&mut self) -> &str { self.tree.name.get_mut() }
             pub fn done(self) -> &'a Tree { self.tree }
         }",
    );
    let borrows =
        |name: &str| view["functions"].find("symbol", &format!("__blood_good__{name}"))["borrows"].clone();
    for of_self in
        ["Tree__drain", "Tree__name_mut", "Tree__first", "Tree__part", "Tree__pen", "Tree__kid", "Pen__name"]
    {
        assert_eq!(borrows(of_self), Json::parse(r#"[[{"param": 0}]]"#), "{of_self}");
    }
    assert_eq!(borrows("Pen__done"), Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    assert!(functions(&view).contains(&"Drained::next".into()));
    // Of such a `&mut`, Blood calls the `&mut self` methods by where it is.
    let lent: Vec<_> = (view["functions"].list().iter())
        .filter(|f| f.keys().contains(&"lent_symbol"))
        .map(|f| f["lent_symbol"].str())
        .collect();
    assert_eq!(lent.len(), 6, "{lent:?}");
    assert!(lent.contains(&"__blood_good__0lent__Tree__drain"), "{lent:?}");
}

/// The `pub type` says which lifetimes a type has. A value for others would not be one of that type.
#[test]
fn lifetimes_of_the_alias() {
    let source = "
        pub struct Two<'a, T>(&'a str, T);
        impl<'a> Two<'a, &'a str> { pub fn swap(&mut self) { std::mem::swap(&mut self.0, &mut self.1) } }
        impl<'a, T> Two<'a, T> { pub fn first(&self) -> &'a str { self.0 } }
        #[blood::expose] pub type Same<'a> = Two<'a, &'a str>;
        #[blood::expose] pub type Fixed = Two<'static, &'static [u8]>;
        #[blood::visible] pub fn first(two: &Fixed) -> &str { two.0 }";
    let all = view(source);
    assert_eq!(functions(&all), ["Fixed::first", "Same::first", "Same::swap", "first"]);
    let types = &all["types"];
    assert_eq!(types.find("name", "Same")["lifetimes"], Json::Number(1));
    assert_eq!(types.find("name", "Fixed").keys(), ["name", "kind", "size", "drop", "send", "sync"]);
    let first = all["functions"].find("symbol", "__blood_good__Same__first");
    assert_eq!(first["borrows"], Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    for function in [
        "pub fn f<'a, 'b>(a: &'a str, b: &'b str) -> Two<'a, &'b str> { Two(a, b) }",
        "pub fn f<'a, 'b>(two: Two<'a, &'b str>) {}",
        "pub fn f<'a>(a: &'a str) -> Two<'a, &'a [u8]> { Two(a, &[]) }",
        "pub fn f<'a>(two: &Two<'a, &'static [u8]>) {}",
    ] {
        refused(&format!("{source} #[blood::visible] {function}"), &["`f`", "as Blood knows it"]);
    }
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
    refused(
        "pub struct Few<const N: usize>([u8; N]); #[blood::expose] pub type All<const N: usize> = Few<N>;",
        &["`All`", "a constant as a parameter"],
    );
    refused("#[blood::expose] pub type Byte = u8;", &["`Byte`", "struct, enum or union"]);
    refused("#[blood::expose] pub type Bytes = Vec<u8>;", &["`Bytes`", "crosses", "as it is"]);
    refused("#[blood::expose] pub type Name = String;", &["`Name`", "crosses", "as it is"]);
    let set = "std::collections::BTreeSet<String>";
    let twice = format!("#[blood::expose] pub type A = {set}; #[blood::expose] pub type B = {set};");
    refused(&twice, &["`B`", "already", "`A`"]);
    refused(
        "#[blood::visible] pub fn f(x: &std::collections::BinaryHeap<u8>) {}",
        &["`x`", "generic", "#[blood::expose] pub type"],
    );
    refused(
        "#[blood::expose(methods = [reserve])] pub type Set = std::collections::HashSet<f64>;",
        &["`Set`", "no public method `reserve`"],
    );
    refused("pub struct S { v: u8 } #[blood::expose] pub type T = S;", &["`T`", "blood::visible"]);
}
