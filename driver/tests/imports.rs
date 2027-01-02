//! Crates that Blood imports as they are: what of their public API is there, under which names, and why the rest is not.

mod common;

use common::json::Json;
use common::*;
use std::path::Path;
use std::process::{Command, Stdio};

/// What no reason and no message for an import may contain. Whoever imports a crate writes no Rust.
const NOT_FOR_USERS: [&str; 7] = ["mark", "expose", "visible", "bridge", "#[", "__blood", "cargo blood build"];

/// The driver ends with 1, and cargo says that in its own way.
const REFUSED: Option<i32> = Some(101);

struct Imported {
    views: Vec<(String, Json)>,
    stderr: String,
    code: Option<i32>,
}

/// Imports `crates`, each with its name and its `lib.rs`. Each can use those in front of it. `more` has a line for what
/// the request says about a crate besides its path, as `name: "require": ["bad"]`, and `name: -` leaves it out of the list.
fn import(crates: &[(&str, &str)], more: &str) -> Imported {
    import_with("", crates, more)
}

/// The same for crates that all have the `dependencies` besides each other, as lines of a `Cargo.toml`.
fn import_with(dependencies: &str, crates: &[(&str, &str)], more: &str) -> Imported {
    let dir = fresh_dir("imports");
    let (mut dependencies, mut request) = (dependencies.to_string(), Vec::new());
    let (mut source, mut listed) = (String::new(), Vec::new());
    for (name, text) in crates {
        let path = write_crate(&dir, name, &dependencies, &[("src/lib.rs", text)]);
        dependencies += &format!("{name} = {{ path = {path:?} }}\n");
        let said = more.lines().filter_map(|line| line.trim().split_once(": ")).find(|(of, _)| of == name);
        let said = said.map(|(_, said)| said).unwrap_or_default();
        if said == "-" {
            continue;
        }
        let said = if said.is_empty() { String::new() } else { format!(", {said}") };
        request.push(format!(r#"{{"name": "{name}", "as": "{name}", "path": {path:?}{said}}}"#));
        source += &format!("extern crate {name} as {name};\n");
        listed.push(name.to_string());
    }
    let file = dir.join("request.json");
    let request = format!(
        "{{\"target\": \"x86_64-unknown-linux-gnu\", \"profile\": {{}},\n \"crates\": [{}]}}\n",
        request.join(",\n  ")
    );
    std::fs::write(&file, request).unwrap();
    let krate = write_crate(&dir, "imported", &dependencies, &[("src/lib.rs", &source)]);
    let out = Command::new(env!("CARGO"))
        .args(["rustc", "--offline", "--release", "--lib", "--crate-type", "staticlib"])
        .args(["--config", "profile.release.panic=\"unwind\"", "--", "--cfg"])
        .arg(format!("blood_import={file:?}"))
        .current_dir(krate)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .env("CARGO_BUILD_BUILD_DIR", dir.join("target"))
        // As `cargo blood build` does. rustup's own `rustc` would be another version for crates of the registry, whose
        // directories have no `rust-toolchain.toml` above them.
        .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
        .env("RUSTC_WORKSPACE_WRAPPER", BLOOD_RUSTC)
        .env("RUSTC_WRAPPER", BLOOD_RUSTC)
        .env("BLOOD_IMPORT", &file)
        .env_remove("BLOOD_RUSTC_CACHE")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let deps = dir.join("target/release/deps");
    let view = |name: &String| {
        let text = std::fs::read_to_string(deps.join(format!("{name}.bview.json"))).ok()?;
        Some((name.clone(), Json::parse(&text)))
    };
    let views: Vec<_> = listed.iter().filter_map(view).collect();
    let imported = Imported { views, stderr: stderr(&out), code: out.status.code() };
    if out.status.success() {
        assert_eq!(imported.views.len(), listed.len(), "{}", imported.stderr);
        let library = names(&deps).into_iter().find(|name| name.ends_with(".a")).expect("a library");
        let digest = digest(&deps.join(library));
        for (name, view) in &imported.views {
            assert_eq!(view["crate"].str(), name);
            assert_eq!(view["lib_digest"].str(), digest);
        }
    } else {
        assert!(imported.views.is_empty(), "a view of an import that has failed");
    }
    for (item, reason) in imported.views.iter().flat_map(|(name, _)| imported.skipped(name)) {
        for word in NOT_FOR_USERS {
            assert!(!reason.contains(word), "`{word}` in the reason of `{item}`: {reason}");
        }
    }
    imported
}

/// The same for crates that can be imported.
fn good(crates: &[(&str, &str)], more: &str) -> Imported {
    let imported = import(crates, more);
    assert_eq!(imported.code, Some(0), "{}", imported.stderr);
    imported
}

fn optional<'a>(object: &'a Json, key: &str) -> Option<&'a str> {
    (object.keys().contains(&key) && object[key] != Json::Null).then(|| object[key].str())
}

impl Imported {
    fn view(&self, krate: &str) -> &Json {
        &self.views.iter().find(|(name, _)| name == krate).expect("it is in the list").1
    }

    /// As Blood calls them: `civil.Date.new`.
    fn functions(&self, krate: &str) -> Vec<String> {
        let name = |f: &Json| {
            let of = optional(f, "owner").or(optional(f, "module"));
            of.map(|of| format!("{of}.")).unwrap_or_default() + f["name"].str()
        };
        self.view(krate)["functions"].list().iter().map(name).collect()
    }

    fn function(&self, krate: &str, name: &str) -> &Json {
        let at = self.functions(krate).iter().position(|f| f == name);
        &self.view(krate)["functions"].list()[at.unwrap_or_else(|| panic!("no `{name}`: {:?}", self.skipped(krate)))]
    }

    fn has(&self, krate: &str, name: &str) -> bool {
        self.functions(krate).iter().any(|f| f == name)
    }

    fn types(&self, krate: &str) -> Vec<&str> {
        self.view(krate)["types"].list().iter().map(|t| t["name"].str()).collect()
    }

    /// What each type parameter of the type needs.
    fn needs(&self, krate: &str, name: &str) -> Vec<Vec<&str>> {
        let elements = &self.view(krate)["types"].find("name", name)["elements"];
        elements.list().iter().map(|e| e["needs"].list().iter().map(Json::str).collect()).collect()
    }

    fn skipped(&self, krate: &str) -> Vec<(&str, &str)> {
        self.view(krate)["skipped"].list().iter().map(|s| (s["item"].str(), s["reason"].str())).collect()
    }

    /// By the path in Rust: `civil::Date::new`.
    fn reason(&self, krate: &str, item: &str) -> Option<String> {
        self.skipped(krate).iter().find(|(name, _)| *name == item).map(|(_, reason)| reason.to_string())
    }

    fn why(&self, krate: &str, item: &str) -> String {
        self.reason(krate, item).unwrap_or_else(|| panic!("`{item}` is not left out: {:?}", self.skipped(krate)))
    }

    /// The path in Blood at which an item is that has another one in Rust, too.
    fn instead(&self, krate: &str, item: &str) -> &str {
        self.view(krate)["skipped"].find("item", item)["instead"].str()
    }
}

#[test]
fn all_that_is_public() {
    let source = "
        pub struct Top(u8);
        impl Top { pub fn new() -> Top { Top(1) } pub fn get(&self) -> u8 { self.0 } fn own(&self) {} }
        pub enum Kind { A, B(u32) }
        pub fn free(x: Kind) -> u32 { match x { Kind::A => 0, Kind::B(x) => x } }
        pub mod a {
            pub struct Inner { v: Vec<u8> }
            impl Inner { pub fn new() -> Inner { Inner { v: vec![1] } } pub fn first(&self) -> u8 { self.v[0] } }
            pub enum Kind { C, D }
            pub fn free(x: &Inner) -> Kind { if x.v.is_empty() { Kind::C } else { Kind::D } }
        }
        mod private { pub fn not_there() {} }";
    let all = good(&[("shapes", source)], "");
    for name in ["Top.new", "Top.get", "free", "a.Inner.new", "a.Inner.first", "a.free"] {
        assert!(all.has("shapes", name), "no `{name}` in {:?}", all.functions("shapes"));
    }
    for name in ["Top", "Kind", "a.Inner", "a.Kind"] {
        assert!(all.types("shapes").contains(&name), "no `{name}` in {:?}", all.types("shapes"));
    }
    let all_functions = all.functions("shapes").join(" ");
    assert!(!all_functions.contains("own") && !all_functions.contains("not_there"), "{all_functions}");
    let free = all.function("shapes", "a.free");
    assert_eq!(free["module"].str(), "a");
    assert_eq!(free["symbol"].str(), "__blood_shapes__a__0free");
    assert_eq!(free["result"]["name"].str(), "a.Kind");
    assert!(!free["result"].keys().contains(&"crate"), "a type of its own");
    assert_eq!(all.function("shapes", "a.Inner.new")["symbol"].str(), "__blood_shapes__a__0Inner__new");
}

#[test]
fn one_name_in_two_modules() {
    let module = "pub struct Iter(u8); impl Iter { pub fn new() -> Iter { Iter(1) } }";
    let all = good(&[("both", &format!("pub mod map {{ {module} }} pub mod set {{ {module} }}"))], "");
    assert_eq!(all.types("both"), ["map.Iter", "set.Iter"]);
    let symbol = |name| all.function("both", name)["symbol"].str();
    assert_ne!(symbol("map.Iter.new"), symbol("set.Iter.new"));
}

#[test]
fn the_shortest_path() {
    let source = "
        pub mod a { pub mod b { pub struct T(u8); impl T { pub fn new() -> T { T(1) } } } }
        pub use a::b::T as T;
        pub mod z { pub struct U(u8); impl U { pub fn new() -> U { U(1) } } }
        pub mod y { pub use crate::z::U; }
        pub mod again { pub use crate::a::*; pub use crate as whole; }";
    let all = good(&[("paths", source)], "");
    assert_eq!(all.types("paths"), ["T", "y.U"]);
    assert!(all.has("paths", "T.new") && all.has("paths", "y.U.new"));
    assert_eq!(all.instead("paths", "a::b::T"), "T");
    assert_eq!(all.instead("paths", "z::U"), "y.U");
}

#[test]
fn hidden_and_internal() {
    let source = "
        #[doc(hidden)] pub struct H;
        pub mod __private { pub fn inside() {} pub fn both() {} }
        #[doc(hidden)] pub mod secret { pub struct S(u8); impl S { pub fn new() -> S { S(1) } } }
        #[doc(hidden)] pub use secret::S as Again;
        #[doc(hidden)]
        // Why it is hidden: see [`secret`].
        pub use secret::S as Commented;
        #[doc(hidden)] // For the macros [only].
        /// What it is.
        #[allow(unused_imports)]
        /* And
           more. */
        pub use secret::S as Documented;
        #[doc(inline, hidden)] pub use secret::S as Inlined;
        #[doc( hidden , inline )] pub use secret::S as Spaced;
        #[doc(hidden)] pub use std::primitive::u8 as Byte;
        #[doc(no_inline)]
        #[doc(alias = \"hidden\")]
        pub use open::shown;
        pub mod open { pub fn shown() {} }
        pub use __private::both;
        pub struct Good(u8);
        impl Good { pub fn new() -> Good { Good(1) } #[doc(hidden)] pub fn trick(&self) {} pub fn __raw(&self) {} }";
    let all = good(&[("hides", source)], "");
    assert_eq!(all.functions("hides").iter().filter(|f| !f.starts_with("Good")).collect::<Vec<_>>(), ["both", "shown"]);
    assert_eq!(all.types("hides"), ["Good"]);
    for (item, _) in all.skipped("hides") {
        for name in ["H", "__private", "inside", "secret", "S", "Again", "Commented", "Documented", "Inlined", "Spaced", "Byte", "trick", "__raw"] {
            assert!(item.split("::").all(|part| part != name), "`{item}` is in `skipped`");
        }
    }
}

#[test]
fn bounds_of_the_impls() {
    let source = "
        use std::hash::Hash;
        pub struct Map<K, V>(Vec<(K, V)>);
        pub struct Iter<'a, K, V>(std::slice::Iter<'a, (K, V)>);
        impl<K, V> Map<K, V> { pub fn new() -> Self { Map(Vec::new()) } }
        impl<K: Hash + Eq, V> Map<K, V> {
            pub fn insert(&mut self, k: K, v: V) { self.0.push((k, v)) }
            pub fn sort(&mut self) where K: Ord { self.0.sort_by(|a, b| a.0.cmp(&b.0)) }
            pub fn iter(&self) -> Iter<'_, K, V> { Iter(self.0.iter()) }
        }
        impl<'a, K, V> Iterator for Iter<'a, K, V> {
            type Item = (&'a K, &'a V);
            fn next(&mut self) -> Option<Self::Item> { self.0.next().map(|e| (&e.0, &e.1)) }
        }";
    let all = good(&[("maps", source)], "");
    assert_eq!(all.needs("maps", "Map"), [vec!["eq", "hash"], vec![]]);
    assert_eq!(all.needs("maps", "Iter"), [vec!["eq", "hash"], vec![]]);
    for name in ["Map.new", "Map.insert", "Map.iter", "Iter.next"] {
        assert!(all.has("maps", name), "no `{name}`: {:?}", all.skipped("maps"));
    }
    assert_eq!(all.why("maps", "Map::sort"), "needs `K: Ord`, and `Map` asks only for `Hash + Eq`");
}

/// Those of serde count like the others, though the import itself does not depend on serde.
#[test]
fn bounds_of_serde() {
    let source = "
        use serde::{Deserialize, Serialize, de::DeserializeOwned};
        pub struct Log<T>(Vec<T>);
        impl<T> Log<T> { pub fn new() -> Self { Log(Vec::new()) } pub fn len(&self) -> usize { self.0.len() } }
        impl<T: Serialize> Log<T> {
            pub fn add(&mut self, x: T) { self.0.push(x) }
            pub fn iter(&self) -> Iter<'_, T> { Iter(self.0.iter()) }
        }
        pub struct Iter<'a, T>(std::slice::Iter<'a, T>);
        impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T; fn next(&mut self) -> Option<&'a T> { self.0.next() } }
        pub struct Inbox<'de, T>(Vec<T>, &'de str);
        impl<'de, T: Deserialize<'de>> Inbox<'de, T> {
            pub fn new(of: &'de str) -> Self { Inbox(Vec::new(), of) }
            pub fn add(&mut self, x: T) { self.0.push(x) }
        }
        pub struct Both<T>(Vec<T>);
        impl<T: Serialize + DeserializeOwned + Clone> Both<T> {
            pub fn new() -> Self { Both(Vec::new()) }
            pub fn add(&mut self, x: T) { self.0.push(x) }
        }";
    let all = import_with("serde = \"1.0.228\"\n", &[("keeps", source)], "");
    assert_eq!(all.code, Some(0), "{}", all.stderr);
    for (name, needs) in [("Log", vec!["write"]), ("Iter", vec!["write"]), ("Inbox", vec!["read"]), ("Both", vec!["clone", "read", "write"])] {
        assert_eq!(all.needs("keeps", name), [needs], "`{name}`");
    }
    for name in ["Log.new", "Log.len", "Log.add", "Log.iter", "Iter.next", "Inbox.new", "Inbox.add", "Both.new", "Both.add"] {
        assert!(all.has("keeps", name), "no `{name}`: {:?}", all.skipped("keeps"));
    }
}

/// Without `alloc` and `std`, serde has no texts and no lists, and no value of Blood crosses through it.
#[test]
fn serde_without_texts() {
    let source = "
        use serde::{Deserialize, Serialize, de::DeserializeOwned};
        pub fn write<T: Serialize>(x: &T) -> u8 { let _ = x; 1 }
        pub fn show(x: &impl Serialize) -> u8 { let _ = x; 1 }
        pub fn read<T: DeserializeOwned>() -> Option<T> { None }
        pub fn lent<'de, T: Deserialize<'de>>(x: &'de str) -> Option<T> { let _ = x; None }
        pub fn same<T: Serialize + PartialEq>(x: T, y: T) -> bool { x == y }
        pub fn many<T>(x: Vec<T>) -> usize where Vec<T>: Serialize { x.len() }
        pub fn good<T>(x: T) -> T { x }
        pub struct Log<T>(Vec<T>);
        impl<T> Log<T> { pub fn new() -> Self { Log(Vec::new()) } pub fn len(&self) -> usize { self.0.len() } }
        impl<T: Serialize> Log<T> { pub fn add(&mut self, x: T) { self.0.push(x) } }
        impl<T> Log<T> { pub fn put(&mut self, x: T) where T: Serialize { self.0.push(x) } pub fn all<S: Serialize>(&self, x: &S) { let _ = x; } }
        pub struct Strict<T: Serialize>(T);
        impl<T: Serialize> Strict<T> { pub fn new(x: T) -> Self { Strict(x) } }";
    let bare = "serde = { version = \"1.0.228\", default-features = false }\n";
    let all = import_with(bare, &[("bare", source)], "");
    assert_eq!(all.code, Some(0), "{}", all.stderr);
    assert_eq!(all.functions("bare"), ["Log.new", "Log.len", "good"]);
    assert_eq!(all.types("bare"), ["Log"]);
    for (item, of) in [
        ("write", "Serialize"),
        ("show", "Serialize"),
        ("read", "DeserializeOwned"),
        ("lent", "Deserialize<'de>"),
        ("same", "Serialize"),
        ("Log::all", "Serialize"),
        ("Strict", "Serialize"),
    ] {
        let why = "and no type of Blood has it where serde is built without its feature `alloc`";
        assert_eq!(all.why("bare", item), format!("works for any type with serde's `{of}`, {why}"), "`{item}`");
    }
    for item in ["many", "Log::add", "Log::put"] {
        assert!(!all.why("bare", item).is_empty());
    }
    // One of the two features is enough.
    let some = import_with(&bare.replace("false", "false, features = [\"alloc\"]"), &[("bare", source)], "");
    assert_eq!(some.code, Some(0), "{}", some.stderr);
    for name in ["write", "show", "read", "lent", "same", "Log.add", "Strict.new"] {
        assert!(some.has("bare", name), "no `{name}`: {:?}", some.skipped("bare"));
    }
}

#[test]
fn copy_shuts_nobody_out() {
    let source = "
        pub struct Cell<T>(T);
        impl<T> Cell<T> { pub fn new(x: T) -> Self { Cell(x) } pub fn swap(&mut self, x: T) -> T { std::mem::replace(&mut self.0, x) } }
        impl<T: Copy> Cell<T> { pub fn get(&self) -> T { self.0 } }
        pub struct Bits<T>(T);
        impl<T: Copy> Bits<T> { pub fn new(x: T) -> Self { Bits(x) } }
        impl<T> Bits<T> { pub fn into_inner(self) -> T { self.0 } }";
    let all = good(&[("cells", source)], "");
    assert_eq!(all.needs("cells", "Cell"), [Vec::<&str>::new()]);
    assert!(all.has("cells", "Cell.new") && all.has("cells", "Cell.swap"));
    assert_eq!(all.why("cells", "Cell::get"), "needs `T: Copy`, and `Cell` asks for nothing");
    // Every constructor asks for it.
    assert!(all.needs("cells", "Bits")[0].contains(&"copy"));
    assert!(all.has("cells", "Bits.new") && all.has("cells", "Bits.into_inner"));
}

#[test]
fn a_name_for_one_form() {
    let source = "
        pub trait Pixel { const SIZE: usize; }
        pub struct RgbPixel(u8);
        impl Pixel for RgbPixel { const SIZE: usize = 3; }
        pub struct Image<P: Pixel>(Vec<P>, u32);
        impl<P: Pixel> Image<P> { pub fn new(width: u32) -> Self { Image(Vec::new(), width) } pub fn width(&self) -> u32 { self.1 } }
        pub type Rgb = Image<RgbPixel>;
        pub fn load() -> Rgb { Image::new(7) }
        pub type Numbers = Vec<u8>;
        pub fn numbers() -> Numbers { vec![1] }";
    let all = good(&[("images", source)], "");
    for name in ["Rgb.new", "Rgb.width", "load", "numbers"] {
        assert!(all.has("images", name), "no `{name}`: {:?}", all.skipped("images"));
    }
    assert!(!all.types("images").contains(&"Image"));
    let why = all.why("images", "Image");
    assert_eq!(why, "works for any type with the trait `Pixel`, and no type of Blood has it");
    // That one is a list of Blood's own, and no type of the crate.
    assert_eq!(all.function("images", "numbers")["result"]["kind"].str(), "vec");
}

#[test]
fn types_of_std() {
    let source = "
        use std::{alloc::Layout, num::NonZeroU128, sync::Weak, time::Duration};
        pub fn room(x: NonZeroU128) -> u128 { x.get() }
        pub fn shared(x: Weak<String>) -> usize { x.strong_count() }
        pub fn at(x: Layout) -> Layout { x }
        pub fn later(x: Duration, of: String) -> Duration { drop(of); x }
        pub fn read() -> Result<u8, std::io::Error> { Ok(1) }";
    let all = good(&[("first", source), ("second", "pub fn more(x: std::num::NonZeroU128) -> u128 { x.get() }")], "");
    for name in ["NonZeroU128.new", "NonZeroU128.get", "room", "at", "later", "read"] {
        assert!(all.has("first", name), "no `{name}`: {:?}", all.skipped("first"));
    }
    assert_eq!(all.why("first", "shared"), "takes a `std::sync::Weak<String>`, which has no name in Blood");
    for name in ["Layout", "Error"] {
        assert!(all.types("first").contains(&name), "{:?}", all.types("first"));
    }
    assert!(!all.types("first").contains(&"Duration") && !all.types("first").contains(&"String"));
    // One type for all crates.
    assert!(all.types("second").is_empty(), "{:?}", all.types("second"));
    let taken = &all.function("second", "more")["params"].list()[0]["type"];
    assert_eq!((taken["crate"].str(), taken["name"].str()), ("first", "NonZeroU128"));
}

const BACK: &str = "pub struct Thing(u8); impl Thing { pub fn new() -> Thing { Thing(1) } pub fn get(&self) -> u8 { self.0 } }";

#[test]
fn re_exports_belong_to_the_crate() {
    let crates = [("back", BACK), ("front", "pub use back::Thing; pub use back;")];
    let alone = good(&crates, "back: -");
    assert!(alone.has("front", "Thing.new"), "{:?}", alone.functions("front"));
    assert_eq!(alone.types("front"), ["Thing"]);
    let both = good(&crates, "");
    assert!(both.has("back", "Thing.new"));
    assert!(both.types("front").is_empty() && both.functions("front").is_empty());
    assert_eq!(both.instead("front", "Thing"), "back.Thing");
}

#[test]
fn two_crates_share_a_type() {
    let front = "
        pub fn take(x: back::Thing) -> u8 { x.get() }
        pub fn all(f: impl Fn(&back::Thing) -> u8) -> u8 { f(&back::Thing::new()) }";
    let crates = [("back", BACK), ("front", front)];
    let both = good(&crates, "");
    let taken = &both.function("front", "take")["params"].list()[0]["type"];
    assert_eq!((taken["crate"].str(), taken["name"].str()), ("back", "Thing"));
    assert!(both.has("front", "all"));
    let alone = good(&crates, "back: -");
    assert_eq!(alone.why("front", "take"), "needs the type `Thing` of the crate `back`: add `back` to `crates`");
}

/// Blood takes the wrappers of a crate by its name, and those that are there once by the name of the library.
#[test]
fn symbols_of_more_wrappers() {
    let back = "
        pub struct Tree(u8);
        impl Tree {
            pub fn new() -> Tree { Tree(1) }
            pub fn grow(&mut self) { self.0 += 1 }
            pub fn same(&mut self) -> &mut Tree { self }
        }
        pub mod flat {
            pub struct Leaf(u8);
            impl Leaf {
                pub fn new() -> Leaf { Leaf(1) }
                pub fn same(&mut self) -> &mut Leaf { self }
            }
        }";
    let front = "pub fn all(f: impl Fn(back::Tree) -> String) -> String { f(back::Tree::new()) }";
    let both = good(&[("back", back), ("front", front)], "");
    for (name, symbol) in [
        ("Tree.grow", "__blood_back__0lent__Tree__grow"),
        ("flat.Leaf.same", "__blood_back__0lent__flat__0Leaf__same"),
    ] {
        assert_eq!(both.function("back", name)["lent_symbol"].str(), symbol);
    }
    let helpers = both.view("front")["helpers"].list();
    assert!(!helpers.is_empty());
    for helper in helpers {
        assert!(helper["symbol"].str().starts_with("__blood_imported__0"), "{}", helper["symbol"].str());
    }
}

/// Whoever adds a crate writes the name of its package, and Rust can have another one for it.
#[test]
fn a_crate_to_add_has_the_name_of_its_package() {
    let take = |krate: &str| format!("pub fn take(x: {krate}::Thing) -> u8 {{ x.get() }}");
    let dashed = good(&[("back-end", BACK), ("front", &take("back_end"))], "back-end: -");
    let why = "needs the type `Thing` of the crate `back-end`: add `back-end` to `crates`";
    assert_eq!(dashed.why("front", "take"), why);

    let dir = fresh_dir("renamed");
    let path = write_crate(&dir, "thing-5", "", &[("src/lib.rs", BACK)]);
    let manifest = std::fs::read_to_string(path.join("Cargo.toml")).unwrap();
    std::fs::write(path.join("Cargo.toml"), format!("{manifest}\n[lib]\nname = \"things\"\n")).unwrap();
    let source = format!("{} pub type Other = things::Thing;", take("things"));
    let renamed = import_with(&format!("thing-5 = {{ path = {path:?} }}\n"), &[("front", &source)], "");
    assert_eq!(renamed.code, Some(0), "{}", renamed.stderr);
    for item in ["take", "Other"] {
        let why = "needs the type `Thing` of the crate `thing-5`: add `thing-5` to `crates`";
        assert_eq!(renamed.why("front", item), why);
    }
}

#[test]
fn one_refusal_stops_nothing() {
    let source = "
        pub trait Pixel { fn of(&self) -> u8; }
        pub fn bad(x: &'static dyn std::any::Any) -> &'static dyn std::any::Any { x }
        pub fn show(x: impl Pixel) -> u8 { x.of() }
        pub async fn later() -> u8 { 1 }
        pub struct Pair<const N: usize>([u8; N]);
        pub fn pair(x: Pair<2>) -> u8 { x.0[0] }
        pub fn good(x: u8) -> u8 { x }
        pub struct Good(u8);
        impl Good { pub fn new() -> Good { Good(1) } pub fn wide(&self) -> &'static dyn std::any::Any { &1u8 } }";
    let all = good(&[("mixed", source)], "");
    for name in ["good", "Good.new"] {
        assert!(all.has("mixed", name), "{:?}", all.functions("mixed"));
    }
    assert!(all.why("mixed", "bad").contains("dyn std::any::Any"));
    assert!(all.why("mixed", "Good::wide").contains("dyn std::any::Any"));
    assert_eq!(all.why("mixed", "show"), "works for any type with the trait `Pixel`, and no type of Blood has it");
    assert_eq!(all.why("mixed", "later"), "is `async`, which an import can't wait for yet");
    let why = all.why("mixed", "Pair");
    assert!(why.contains("a constant as a parameter"), "{why}");
    assert_eq!(all.why("mixed", "pair"), "takes a `Pair<2>`, which has a private field, so Blood cannot see into it");
}

#[test]
fn what_has_no_form_in_blood() {
    let source = "
        pub const MOST: u8 = 1;
        pub static NAME: &str = \"x\";
        #[macro_export] macro_rules! twice { ($x:expr) => { $x + $x } }
        pub async fn later() -> u8 { 1 }
        pub union Either { pub a: u8, pub b: i8 }
        pub trait Walks { fn walk(&self) -> u8; }
        pub struct Dog(u8);
        impl Dog { pub const LEGS: u8 = 4; pub fn new() -> Dog { Dog(1) } }
        impl Walks for Dog { fn walk(&self) -> u8 { self.0 } }";
    let all = good(&[("forms", source)], "");
    let items = ["MOST", "NAME", "twice", "later", "Either", "Walks"];
    let reasons: std::collections::BTreeSet<String> = items.iter().map(|item| all.why("forms", item)).collect();
    assert_eq!(reasons.len(), items.len(), "{reasons:?}");
    assert_eq!(all.why("forms", "Dog::LEGS"), all.why("forms", "MOST"));
    assert!(all.has("forms", "Dog.walk"), "{:?}", all.functions("forms"));
}

/// What a crate shows of the standard library and that is no type is left out like its own.
#[test]
fn what_is_of_std_and_has_no_form_in_blood() {
    let source = "
        pub use std::io::Read;
        pub use std;
        pub extern crate alloc;
        pub mod a { pub use std::any::Any; }
        pub fn good() {}";
    let all = good(&[("shows", source)], "");
    assert_eq!(all.functions("shows"), ["good"]);
    for item in ["Read", "a::Any"] {
        assert_eq!(all.why("shows", item), "is a trait of Rust's standard library, and Blood gets types and functions only");
    }
    for item in ["std", "alloc"] {
        assert_eq!(all.why("shows", item), "is Rust's standard library, and only the types of it that the crate needs are there");
    }
    let refused = import(&[("shows", source)], "shows: \"require\": [\"Read\"]");
    assert_eq!(refused.code, REFUSED);
    assert!(refused.stderr.contains("is a trait of Rust's standard library"), "{}", refused.stderr);
}

#[test]
fn exact_numbers() {
    let bag = "
        pub struct Bag<T: Ord>(Vec<T>);
        impl<T: Ord> Bag<T> {
            pub fn new() -> Self { Bag(Vec::new()) }
            pub fn add(&mut self, x: T) { self.0.push(x) }
            pub fn largest(&self) -> Option<&T> { self.0.iter().max() }
        }";
    let other = "pub fn count<T: Ord>(x: &bags::Bag<T>) -> bool { x.largest().is_some() }";
    let all = good(&[("bags", bag), ("other", other)], "bags: \"exact\": [\"u64\"]");
    let is_exact = |element: &Json| element.keys().contains(&"exact") && element["exact"] == Json::Bool(true);
    for (krate, name) in [("bags", "Bag.largest"), ("other", "count")] {
        assert!(is_exact(&all.function(krate, name)["elements"].list()[0]), "`{name}` has no `exact`");
        assert_eq!(all.view(krate)["exact"].list()[0]["type"].str(), "u64");
    }
    assert!(is_exact(&all.view("bags")["types"].find("name", "Bag")["elements"].list()[0]));
    let wrong = import(&[("bags", bag)], "bags: \"exact\": [\"f64\"]");
    assert_eq!(wrong.code, REFUSED);
    assert!(wrong.stderr.contains("`f64` can't be in `exact`"), "{}", wrong.stderr);
}

#[test]
fn required_and_left_out() {
    let source = "
        pub fn bad(x: &'static dyn std::any::Any) -> &'static dyn std::any::Any { x }
        pub struct Good(u8);
        impl Good { pub fn new() -> Good { Good(1) } pub fn wide(&self) -> &'static dyn std::any::Any { &1u8 } }
        pub mod a { pub use crate::Good; }";
    let with = |names: &str| import(&[("strict", source)], &format!("strict: \"require\": [{names}]"));
    for (names, want) in [
        ("\"bad\"", vec!["`bad`", "dyn std::any::Any"]),
        ("\"nothing\"", vec!["has no `nothing`"]),
        ("\"Good.wide\"", vec!["`Good.wide`", "dyn std::any::Any"]),
        ("\"Good.nothing\"", vec!["has no `Good.nothing`"]),
        ("\"a.Good\"", vec!["`a.Good`", "`strict.Good`"]),
    ] {
        let refused = with(names);
        assert_eq!(refused.code, REFUSED, "{names}");
        for part in want {
            assert!(refused.stderr.contains(part), "no `{part}` in {}", refused.stderr);
        }
        let said: Vec<_> = refused.stderr.lines().filter(|line| line.starts_with("error: `")).collect();
        for word in NOT_FOR_USERS {
            assert!(said.iter().all(|line| !line.contains(word)), "`{word}` in {said:?}");
        }
    }
    assert_eq!(with("\"Good\", \"Good.new\"").code, Some(0));
}

#[test]
fn a_function_that_asks_for_the_type() {
    let source = "
        use std::any::{Any, TypeId};
        pub fn is_text<T: 'static>(x: T) -> bool { drop(x); TypeId::of::<T>() == TypeId::of::<String>() }
        pub fn keep<T>(x: T) -> T { x }
        pub struct Store(Vec<Box<dyn Any>>);
        impl Store {
            pub fn new() -> Store { Store(Vec::new()) }
            pub fn put<T: 'static>(&mut self, x: T) { self.0.push(Box::new(x)) }
            pub fn len(&self) -> usize { self.0.len() }
        }";
    let all = good(&[("asks", source)], "");
    for name in ["keep", "Store.new", "Store.len"] {
        assert!(all.has("asks", name), "no `{name}`: {:?}", all.skipped("asks"));
    }
    for item in ["is_text", "Store::put"] {
        let why = "asks which type it was given, and all types of Blood are one to Rust";
        assert_eq!(all.why("asks", item), why);
    }
    // What is found only then can be in `require`, too.
    let refused = import(&[("asks", source)], "asks: \"require\": [\"is_text\"]");
    assert_eq!(refused.code, REFUSED);
    assert!(refused.stderr.contains("`is_text`") && refused.stderr.contains("asks which type"), "{}", refused.stderr);
}

#[test]
fn a_drop_that_asks_for_the_type() {
    let source = "
        use std::any::TypeId;
        pub struct Last<T: 'static>(T);
        impl<T: 'static> Last<T> { pub fn new(x: T) -> Self { Last(x) } }
        impl<T: 'static> Drop for Last<T> { fn drop(&mut self) { if TypeId::of::<T>() == TypeId::of::<u8>() { print!(\"\") } } }
        pub fn good() -> u8 { 1 }";
    let all = good(&[("drops", source)], "");
    assert_eq!(all.functions("drops"), ["good"]);
    assert!(all.types("drops").is_empty());
    assert!(all.why("drops", "Last").contains("asks which type"));
}

#[test]
fn one_that_keeps_a_maker() {
    let source = "
        use std::sync::Mutex;
        static KEPT: Mutex<Vec<Box<dyn Fn() -> bool + Send>>> = Mutex::new(Vec::new());
        pub fn keep<T: Default + PartialEq + Send + 'static>(x: T) { KEPT.lock().unwrap().push(Box::new(move || x == T::default())) }
        pub fn good<T: Default>() -> T { T::default() }";
    let all = good(&[("makes", source)], "");
    assert!(all.has("makes", "good"), "{:?}", all.skipped("makes"));
    assert!(all.why("makes", "keep").contains("makes values"), "{}", all.why("makes", "keep"));
}

#[test]
fn required_in_the_crate_itself() {
    let bad = "#[cfg_attr(blood, blood::visible)] pub fn bad(x: &'static dyn std::any::Any) -> &'static dyn std::any::Any { x } pub fn good() {}";
    let refused = import(&[("own", bad)], "");
    assert_eq!(refused.code, REFUSED, "{}", refused.stderr);
    assert!(refused.stderr.contains("`bad`") && refused.stderr.contains("dyn std::any::Any"), "{}", refused.stderr);
    let fine = "#[cfg_attr(blood, blood::visible)] pub fn good() {} pub fn bad(x: &'static dyn std::any::Any) -> &'static dyn std::any::Any { x }";
    assert!(good(&[("own", fine)], "").has("own", "good"));
}

/// A mark asks for what it is on, whatever keeps that out of Blood, as `require` does.
#[test]
fn required_in_the_crate_itself_and_never_there() {
    let mark = "#[cfg_attr(blood, blood::visible)]";
    let dog = "pub struct Dog(u8); impl Dog { pub fn new() -> Dog { Dog(1) } }";
    for (name, source) in [
        ("MOST", format!("{mark} pub const MOST: u8 = 1;")),
        ("NAME", format!("{mark} pub static NAME: u8 = 1;")),
        ("twice", format!("{mark} #[macro_export] macro_rules! twice {{ ($x:expr) => {{ $x + $x }} }}")),
        ("Either", format!("{mark} pub union Either {{ pub a: u8, pub b: i8 }}")),
        ("Table", format!("{mark} pub struct Table<const N: usize>([u8; N]);")),
        ("Any", format!("{mark} pub type Any<T> = Result<T, u8>;")),
        ("Table.len", format!("pub struct Table<const N: usize>([u8; N]); impl<const N: usize> Table<N> {{ {mark} pub fn len(&self) -> usize {{ N }} }}")),
        ("Dog.LEGS", format!("{dog} impl Dog {{ {mark} pub const LEGS: u8 = 4; }}")),
        ("Dog.walk", format!("{dog} pub trait Walks {{ fn walk(&self) -> &'static dyn std::any::Any; }} impl Walks for Dog {{ {mark} fn walk(&self) -> &'static dyn std::any::Any {{ &1u8 }} }}")),
        // The first trait has the name, and the method that is marked would be there under another one.
        ("Dog.walk_", format!("{dog} pub trait A {{ fn walk(&self) -> u8; }} pub trait B {{ fn walk(&self) -> &'static dyn std::any::Any; }}
            impl A for Dog {{ fn walk(&self) -> u8 {{ 1 }} }} impl B for Dog {{ {mark} fn walk(&self) -> &'static dyn std::any::Any {{ &1u8 }} }}")),
        ("Dog.index_wide", format!("{dog} pub struct Wide(u8); impl std::ops::Index<usize> for Dog {{ type Output = u8; fn index(&self, _: usize) -> &u8 {{ &self.0 }} }}
            impl std::ops::Index<Wide> for Dog {{ type Output = dyn std::any::Any; {mark} fn index(&self, _: Wide) -> &(dyn std::any::Any + 'static) {{ &1u8 }} }}")),
    ] {
        let refused = import(&[("own", &source)], "");
        assert_eq!(refused.code, REFUSED, "`{name}`: {}", refused.stderr);
        assert!(refused.stderr.contains(&format!("error: `{name}` of the crate `own` is required")), "`{name}`: {}", refused.stderr);
    }
    // What is there under a name that Blood has given it is there.
    let fine = format!("{dog}
        impl std::fmt::Display for Dog {{ {mark} fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {{ f.write_str(\"dog\") }} }}
        impl std::ops::Index<usize> for Dog {{ type Output = u8; {mark} fn index(&self, _: usize) -> &u8 {{ &self.0 }} }}
        impl std::ops::Index<&str> for Dog {{ type Output = u8; {mark} fn index(&self, _: &str) -> &u8 {{ &self.0 }} }}
        pub trait Walks {{ fn walk(&self) -> u8; }}
        impl Walks for Dog {{ {mark} fn walk(&self) -> u8 {{ 1 }} }}");
    let all = good(&[("own", &fine)], "");
    for name in ["Dog.to_string", "Dog.index_usize", "Dog.index_str", "Dog.walk"] {
        assert!(all.has("own", name), "no `{name}`: {:?}", all.functions("own"));
    }
}

/// What only an `impl` of a trait names is a part of the API like the rest.
#[test]
fn types_of_std_in_impls_of_traits() {
    let source = "
        use std::alloc::Layout;
        #[derive(Clone, PartialEq, PartialOrd)] pub struct Stamp(f64);
        impl TryFrom<Layout> for Stamp {
            type Error = std::net::AddrParseError;
            fn try_from(_: Layout) -> Result<Stamp, Self::Error> { Ok(Stamp(1.0)) }
        }
        pub trait Reaches { fn ip(&self) -> std::fs::Metadata; }
        impl Reaches for Stamp { fn ip(&self) -> std::fs::Metadata { todo!() } }";
    let all = good(&[("stamps", source)], "");
    for name in ["Layout", "AddrParseError", "Metadata"] {
        assert!(all.types("stamps").contains(&name), "no `{name}`: {:?}", all.types("stamps"));
    }
    for name in ["Stamp.try_from", "Stamp.ip", "Stamp.partial_cmp"] {
        assert!(all.has("stamps", name), "no `{name}`: {:?} {:?}", all.functions("stamps"), all.skipped("stamps"));
    }
    // Blood has that one, and nobody has asked for a name of it.
    assert!(!all.types("stamps").contains(&"Ordering") && all.reason("stamps", "Ordering").is_none());
}

/// Wherever a signature needs a type of the standard library that has a name, it is there: in the bounds of a closure, in what
/// only a `pub type` has, and in the bounds of a parameter.
#[test]
fn types_of_std_that_no_signature_names() {
    let of_closure = "pub fn each(f: impl Fn(std::alloc::Layout) -> u8) -> u8 { f(std::alloc::Layout::new::<u8>()) }";
    let all = good(&[("first", "pub fn nothing() {}"), ("calls", of_closure)], "");
    assert!(all.has("calls", "each"), "{:?}", all.skipped("calls"));
    assert!(all.types("calls").contains(&"Layout") && all.types("first").is_empty(), "{:?}", all.types("calls"));

    let of_alias = "
        use std::{fs::Metadata, num::NonZeroU128};
        pub trait Kind {}
        pub struct Wide; impl Kind for Wide {}
        pub struct Host<K: Kind>(K);
        impl<K: Kind> Host<K> {
            pub fn ip(&self) -> Metadata { todo!() }
            pub fn count(&self) -> NonZeroU128 { NonZeroU128::MIN }
        }
        pub type WideHost = Host<Wide>;
        pub type Call = Box<dyn Fn(std::alloc::Layout) -> u8>;";
    let all = good(&[("names", of_alias)], "");
    for name in ["WideHost.ip", "WideHost.count", "Call.call", "NonZeroU128.get", "Metadata.len"] {
        assert!(all.has("names", name), "no `{name}`: {:?}", all.skipped("names"));
    }
    // The crate itself needs no other one, and one would bring many.
    let why = "needs the type `Permissions` of Rust's standard library, which is not imported";
    assert_eq!(all.why("names", "Metadata::permissions"), why);

    // Here it is the crate that says so.
    let of_trait = "
        pub trait Reaches { fn ip(&self) -> std::fs::Metadata; }
        impl Reaches for std::alloc::Layout { fn ip(&self) -> std::fs::Metadata { todo!() } }
        pub fn now() -> std::alloc::Layout { std::alloc::Layout::new::<u8>() }";
    let all = good(&[("reaches", of_trait)], "");
    assert!(all.has("reaches", "Layout.ip"), "{:?}", all.skipped("reaches"));
    let marked = of_trait.replace("impl Reaches for std::alloc::Layout { fn", "impl Reaches for std::alloc::Layout { #[cfg_attr(blood, blood::visible)] fn");
    assert!(good(&[("reaches", &marked)], "").has("reaches", "Layout.ip"));
    let refused = import(&[("reaches", &marked.replace("-> std::fs::Metadata", "-> &'static dyn std::any::Any"))], "");
    assert_eq!(refused.code, REFUSED, "{}", refused.stderr);
    assert!(refused.stderr.contains("`Layout.ip` of the crate `reaches` is required"), "{}", refused.stderr);

    let of_bound = "
        use std::alloc::Layout;
        pub struct Log(usize);
        impl Log {
            pub fn new() -> Log { Log(0) }
            pub fn add<T: IntoIterator<Item = Layout>>(&mut self, all: T) { self.0 += all.into_iter().count() }
        }";
    let all = good(&[("bounds", of_bound)], "");
    assert!(all.types("bounds").contains(&"Layout"), "{:?} {:?}", all.types("bounds"), all.skipped("bounds"));
    assert!(all.has("bounds", "Log.add"), "{:?}", all.skipped("bounds"));
}

/// If several crates need it, it is the first one's, whatever needs it there.
#[test]
fn a_type_of_std_belongs_to_the_first_crate() {
    let first = "pub fn each(f: impl Fn(std::alloc::Layout)) { f(std::alloc::Layout::new::<u8>()) }";
    let second = "
        pub struct Stamp { pub at: std::alloc::Layout }
        impl Stamp { pub fn get(&self) -> std::alloc::Layout { self.at } }";
    let all = good(&[("first", first), ("second", second)], "");
    assert!(all.types("first").contains(&"Layout"), "{:?}", all.skipped("first"));
    assert!(!all.types("second").contains(&"Layout") && all.has("second", "Stamp.get"), "{:?}", all.skipped("second"));

    // The first crate asks for the second type only once it has the first one, and the other crate asks at once.
    let first = "
        use std::{alloc::Layout, num::NonZeroU128};
        pub fn f(x: NonZeroU128, at: Layout) -> u128 { drop(at); x.get() }";
    let second = "pub fn g(at: std::alloc::Layout) -> bool { at == std::alloc::Layout::new::<u8>() }";
    let all = good(&[("first", first), ("second", second)], "");
    for name in ["NonZeroU128", "Layout"] {
        assert!(all.types("first").contains(&name), "{name}: {:?}", all.types("first"));
    }
    assert!(all.types("second").is_empty(), "{:?}", all.types("second"));
    assert!(all.has("first", "f") && all.has("second", "g"), "{:?} {:?}", all.skipped("first"), all.skipped("second"));
}

#[test]
fn another_name_for_a_type() {
    let source = "
        pub mod a { pub struct Bar(u8); impl Bar { pub fn new() -> Bar { Bar(1) } } }
        mod inside { pub struct Kept(u8); }
        pub type Foo = a::Bar;
        pub type Id = u64;
        pub type Call = fn(u8) -> u8;
        pub type Own = inside::Kept;
        pub type Far = back::Thing;
        pub type Text = String;
        pub type Stamp = std::alloc::Layout;
        pub type Error = a::Bar;
        pub fn now(x: Id) -> std::alloc::Layout { drop(x); std::alloc::Layout::new::<u8>() }
        pub fn read() -> Result<u8, std::io::Error> { Ok(1) }";
    let all = good(&[("back", BACK), ("renames", source)], "back: -");
    assert_eq!(all.instead("renames", "Foo"), "a.Bar");
    assert_eq!(all.why("renames", "Id"), "is another name for `u64`, and only structs and enums have names in Blood");
    assert!(all.why("renames", "Call").contains("fn(u8) -> u8"), "{}", all.why("renames", "Call"));
    assert_eq!(all.why("renames", "Own"), "needs the type `Kept`, which `renames` keeps to itself");
    assert_eq!(all.why("renames", "Far"), "needs the type `Thing` of the crate `back`: add `back` to `crates`");
    assert_eq!(all.why("renames", "Text"), "crosses to Blood as it is, and needs no name there");
    // One of the standard library has no other name here.
    assert!(all.types("renames").contains(&"Stamp"), "{:?}", all.types("renames"));
    assert_eq!(all.function("renames", "now")["result"]["name"].str(), "Stamp");
    assert!(all.reason("renames", "Layout").is_none());
    // The name is taken, though there is no type in Blood that has it.
    assert_eq!(all.instead("renames", "Error"), "a.Bar");
    assert!(all.types("renames").contains(&"IoError") && all.has("renames", "read"), "{:?}", all.types("renames"));
}

/// Nobody can reach these, so they cannot be there, and the mark says that they have to be.
#[test]
fn required_in_the_crate_itself_without_a_path() {
    let mark = "#[cfg_attr(blood, blood::visible)]";
    for (name, source) in [
        ("bad", format!("{mark} fn bad() {{}}")),
        ("inner.bad", format!("mod inner {{ {mark} pub fn bad() {{}} }}")),
        ("inner.Bad", format!("mod inner {{ {mark} pub struct Bad(u8); }}")),
        ("inner.Bad.new", format!("mod inner {{ pub struct Bad(u8); impl Bad {{ {mark} pub fn new() -> Bad {{ Bad(1) }} }} }}")),
        ("bad", format!("#[doc(hidden)] {mark} pub fn bad() {{}}")),
        ("secret.Bad", format!("#[doc(hidden)] pub mod secret {{ {mark} pub struct Bad(u8); }}")),
    ] {
        let source = format!("#![allow(dead_code)] pub fn good() {{}} {source}");
        let refused = import(&[("own", &source)], "");
        assert_eq!(refused.code, REFUSED, "`{name}`: {source}: {}", refused.stderr);
        let message = format!("the crate `own` has no `{name}`, which is required");
        assert!(refused.stderr.contains(&message), "`{name}`: {}", refused.stderr);
    }
    // A module is no item of Blood, so `require` with its path fails in the same way.
    for (name, source) in [
        ("shapes", format!("{mark} pub mod shapes {{ pub fn area() -> u8 {{ 1 }} }}")),
        ("shapes.flat", format!("pub mod shapes {{ {mark} pub mod flat {{ pub fn area() -> u8 {{ 1 }} }} }}")),
        ("inner", format!("{mark} mod inner {{ pub fn area() -> u8 {{ 1 }} }} pub use inner::area;")),
    ] {
        let message = format!("the crate `own` has no `{name}`, which is required");
        let asked = source.replace(mark, "");
        for refused in [import(&[("own", &source)], ""), import(&[("own", &asked)], &format!("own: \"require\": [\"{name}\"]"))] {
            assert_eq!(refused.code, REFUSED, "`{name}`: {source}: {}", refused.stderr);
            assert!(refused.stderr.contains(&message), "`{name}`: {}", refused.stderr);
        }
    }
    // One public path is enough.
    let fine = format!("mod inner {{ {mark} pub fn fine() {{}} }} pub use inner::fine;");
    assert!(good(&[("own", &fine)], "").has("own", "fine"));
}

#[test]
fn orders_and_hashers_of_std() {
    let source = "
        use std::hash::{BuildHasher, DefaultHasher};
        #[derive(PartialEq, PartialOrd)] pub struct Weight(f64);
        impl Weight { pub fn new(x: f64) -> Weight { Weight(x) } }
        pub struct Seed(u8);
        impl Seed { pub fn new() -> Seed { Seed(1) } }
        impl BuildHasher for Seed { type Hasher = DefaultHasher; fn build_hasher(&self) -> DefaultHasher { DefaultHasher::new() } }";
    let all = good(&[("orders", source)], "");
    for name in ["Weight.partial_cmp", "Seed.hash_one"] {
        assert!(all.has("orders", name), "no `{name}`: {:?}", all.skipped("orders"));
    }
}

/// Of the traits of the standard library that a type has, whichever they are, each method is there or has a reason.
#[test]
fn every_trait_of_std() {
    let source = "
        use std::{borrow::Borrow, fmt, os::fd::{AsRawFd, RawFd}};
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)] pub struct Name(String);
        impl Name { pub fn new(x: &str) -> Name { Name(x.into()) } }
        impl Borrow<str> for Name { fn borrow(&self) -> &str { &self.0 } }
        impl PartialEq<str> for Name { fn eq(&self, other: &str) -> bool { self.0 == other } }
        impl fmt::LowerHex for Name { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) } }
        impl AsRawFd for Name { fn as_raw_fd(&self) -> RawFd { 1 } }
        #[derive(PartialEq, Eq, PartialOrd, Ord)] pub struct Words(Vec<u32>);
        impl Words { pub fn new() -> Words { Words(Vec::new()) } }
        impl Iterator for Words { type Item = u32; fn next(&mut self) -> Option<u32> { self.0.pop() } }
        #[derive(Clone, Copy, Debug, PartialEq)] pub struct Point { pub x: u32, pub y: u32 }
        pub struct Text(String);
        impl Text { pub fn new() -> Text { Text(String::new()) } }
        impl PartialEq<str> for Text { fn eq(&self, other: &str) -> bool { self.0 == other } }
        #[derive(PartialEq, Hash)] pub struct Pair<K>(Vec<K>);
        impl<K> Pair<K> { pub fn new() -> Self { Pair(Vec::new()) } }
        pub struct Only<T>(Vec<T>);
        impl<T> Only<T> { pub fn new() -> Self { Only(Vec::new()) } }
        impl std::hash::Hash for Only<String> { fn hash<H: std::hash::Hasher>(&self, to: &mut H) { self.0.hash(to) } }
        impl Iterator for Only<String> { type Item = u32; fn next(&mut self) -> Option<u32> { None } }";
    let all = good(&[("traits", source)], "");
    let functions = all.functions("traits");
    for name in [
        "Name.borrow", "Name.eq", "Name.eq_str", "Name.as_raw_fd", "Name.partial_cmp", "Name.cmp", "Name.hash",
        "Words.next", "Words.nth", "Words.count", "Words.eq", "Words.cmp", "Text.eq",
    ] {
        let count = functions.iter().filter(|f| *f == name).count();
        assert_eq!(count, 1, "`{name}`: {functions:?} {:?}", all.skipped("traits"));
        assert!(all.reason("traits", &name.replace('.', "::")).is_none(), "`{name}` is there and left out");
    }
    // The one of `PartialEq`, and not that of `Iterator`, which takes another iterator.
    assert_eq!(all.function("traits", "Words.eq")["params"].list()[1]["type"]["to"]["name"].str(), "Words");
    // What is in the way is in the method, and the type itself has the trait.
    for name in ["sum", "product", "unzip", "partition", "eq_", "try_fold"] {
        let why = all.why("traits", &format!("Words::{name}"));
        assert!(!why.contains("with the trait `Iterator`"), "`{name}`: {why}");
    }
    assert!(all.why("traits", "Words::sum").contains("`Sum<Self::Item>`"), "{}", all.why("traits", "Words::sum"));
    // Blood compares it itself.
    assert!(!all.has("traits", "Point.eq") && !all.has("traits", "Point.ne"));

    // One reason for all that give an iterator around this one.
    let why = all.why("traits", "Words::Iterator");
    for name in ["map", "filter", "rev", "zip", "take", "peekable"] {
        assert!(why.contains(&format!("`{name}`")), "`{name}`: {why}");
        assert!(all.reason("traits", &format!("Words::{name}")).is_none(), "`{name}` has two reasons");
    }
    assert!(why.ends_with("which have no name in Blood"), "{why}");
    assert!(all.why("traits", "Name::LowerHex").contains("format"), "{}", all.why("traits", "Name::LowerHex"));
    for name in ["Name.to_debug", "Point.to_debug"] {
        assert!(all.has("traits", name), "no `{name}`: {:?}", all.skipped("traits"));
    }
    // Nothing is silent for a type that has the trait only if its values have it.
    for (item, of) in [("Pair::eq", "PartialEq"), ("Pair::hash", "Hash")] {
        let is_there = all.has("traits", &item.replace("::", "."));
        let why = all.reason("traits", item).or(all.reason("traits", &format!("Pair::{of}")));
        assert!(is_there || why.is_some(), "`{item}`: {:?}", all.skipped("traits"));
    }

    for item in ["Only::hash", "Only::Iterator"] {
        let why = all.why("traits", item);
        assert!(why.ends_with("the type has for some lifetimes or parameters only"), "`{item}`: {why}");
    }

    let refused = import(&[("traits", source)], "traits: \"require\": [\"Words.map\"]");
    assert_eq!(refused.code, REFUSED, "{}", refused.stderr);
    assert!(refused.stderr.contains("is required, and cannot be there: its methods"), "{}", refused.stderr);
}

/// What `add_of_std` leaves out reaches the view, though nothing new is there after it.
#[test]
fn a_type_of_std_whose_names_are_taken() {
    let source = "
        pub struct Layout(u8);
        pub fn LayoutLayout() {}
        pub fn now() -> std::alloc::Layout { std::alloc::Layout::new::<u8>() }";
    let all = good(&[("taken", source)], "");
    assert_eq!(all.why("taken", "LayoutLayout"), "has a name that another type of the crate has");
}

#[test]
fn the_shortest_of_two_names_for_one_form() {
    let source = "
        pub trait Pixel {}
        pub struct Red; impl Pixel for Red {}
        pub struct Image<P: Pixel>(u8, std::marker::PhantomData<P>);
        impl<P: Pixel> Image<P> { pub fn width(&self) -> u8 { self.0 } }
        pub mod a { pub mod deep { pub type First = crate::Image<crate::Red>; } }
        pub mod b { pub type Short = crate::Image<crate::Red>; }";
    let all = good(&[("forms", source)], "");
    assert!(all.has("forms", "b.Short.width"), "{:?}", all.skipped("forms"));
    assert_eq!(all.instead("forms", "a::deep::First"), "b.Short");
}

/// What comes out of a method of a trait holds the values of the type it comes from, as what its own methods give.
#[test]
fn bounds_of_what_traits_give() {
    let source = "
        use std::{hash::Hash, ops::Deref};
        pub struct Map<K, V>(Vec<(K, V)>, Inner<K>);
        impl<K: Hash + Eq, V> Map<K, V> {
            pub fn new() -> Self { Map(Vec::new(), Inner(Vec::new())) }
            pub fn iter(&self) -> Iter<'_, K, V> { Iter(self.0.iter()) }
        }
        pub struct Iter<'a, K, V>(std::slice::Iter<'a, (K, V)>);
        pub struct Entry<'a, K, V>(&'a (K, V));
        impl<'a, K, V> Entry<'a, K, V> { pub fn key(&self) -> &K { &self.0.0 } }
        impl<'a, K, V> Iterator for Iter<'a, K, V> {
            type Item = Entry<'a, K, V>;
            fn next(&mut self) -> Option<Self::Item> { self.0.next().map(Entry) }
        }
        pub struct Inner<K>(Vec<K>);
        impl<K> Inner<K> { pub fn len(&self) -> usize { self.0.len() } }
        impl<K, V> Deref for Map<K, V> { type Target = Inner<K>; fn deref(&self) -> &Inner<K> { &self.1 } }
        pub struct Guard<'a, T>(&'a [T]);
        impl<'a, T> Guard<'a, T> { pub fn len(&self) -> usize { self.0.len() } }
        pub trait Locks { type Key; fn lock(&self) -> Guard<'_, Self::Key>; fn again(&self) -> Guard<'_, Self::Key> { self.lock() } }
        impl<K, V> Locks for Map<K, V> { type Key = K; fn lock(&self) -> Guard<'_, K> { Guard(&self.1.0) } }
        pub struct Vacant<'a, K>(&'a K);
        impl<'a, K> Vacant<'a, K> { pub fn key(&self) -> &K { self.0 } }
        pub enum Place<'a, K> { Vacant(Vacant<'a, K>), Nowhere }
        impl<K: Hash + Eq, V> Map<K, V> { pub fn place<'a>(&self, key: &'a K) -> Place<'a, K> { Place::Vacant(Vacant(key)) } }
        pub struct Free<T>(Vec<T>);
        impl<T> Free<T> { pub fn new() -> Self { Free(Vec::new()) } }";
    let all = good(&[("gives", source)], "");
    let keys = vec!["eq", "hash"];
    for (name, needs) in [
        ("Map", vec![keys.clone(), vec![]]),
        ("Iter", vec![keys.clone(), vec![]]),
        ("Entry", vec![keys.clone(), vec![]]),
        ("Inner", vec![keys.clone()]),
        ("Guard", vec![keys.clone()]),
        // `variant` gives it.
        ("Vacant", vec![keys.clone()]),
        ("Free", vec![vec![]]),
    ] {
        assert_eq!(all.needs("gives", name), needs, "`{name}`");
    }
}

/// `std::io::ErrorKind` has variants that only the standard library can name, and a value can be one of them.
#[test]
fn an_enum_with_variants_that_are_not_stable() {
    let source = "
        pub use std::io::ErrorKind;
        pub fn kind(x: bool) -> ErrorKind { if x { ErrorKind::NotFound } else { ErrorKind::Other } }
        pub fn name(x: ErrorKind) -> String { x.to_string() }";
    let all = good(&[("kinds", source)], "");
    assert!(all.has("kinds", "kind") && all.has("kinds", "name"), "{:?}", all.skipped("kinds"));
    assert!(!all.has("kinds", "ErrorKind.variant"));
    let why = all.why("kinds", "ErrorKind::variant");
    assert_eq!(why, "gives a `ErrorKind`, which has variants that are not stable in Rust, and a value can be one of those");
}

/// An import is built for the one version that it names, so what an enum may get later is no reason to hide what it has.
#[test]
fn an_enum_that_may_grow() {
    let source = "
        #[derive(Clone, Copy)] #[non_exhaustive] pub enum Mode { Up, Down }
        #[non_exhaustive] pub enum Size { Small, Of(u8) }
        #[non_exhaustive] pub enum Deep { Text(String), All(Vec<Mode>) }
        pub struct Round(Mode);
        impl Round { pub fn mode(self, x: Mode) -> Round { Round(x) } pub fn get(&self) -> Mode { self.0 } }
        pub fn larger(x: Size) -> Size { match x { Size::Small => Size::Of(1), x => x } }
        pub fn deep(x: Deep) -> Deep { x }";
    let all = good(&[("grows", source)], "");
    for (name, variants) in [("Mode", 2), ("Size", 2), ("Deep", 2)] {
        let of = all.view("grows")["types"].find("name", name);
        assert_eq!(of["variants"].list().len(), variants, "`{name}`");
    }
    for name in ["Round.mode", "Round.get", "larger", "deep"] {
        assert!(all.has("grows", name), "`{name}`: {:?}", all.skipped("grows"));
    }
}

/// A `Vec` is an `AsRef` of a list and of itself, and only the type of the result says which of them a method is.
#[test]
fn one_trait_twice_for_one_type() {
    let source = "
        pub struct Name(pub(crate) String);
        impl Name { pub fn text(&self) -> String { self.0.clone() } }
        pub type Names = Vec<(Name, Name)>;
        pub type Many = Vec<Name>;
        pub struct Both(Name, Many);
        impl AsRef<Name> for Both { fn as_ref(&self) -> &Name { &self.0 } }
        impl AsRef<Many> for Both { fn as_ref(&self) -> &Many { &self.1 } }
        impl AsRef<str> for Both { fn as_ref(&self) -> &str { &self.0.0 } }
        pub fn names() -> Names { Vec::new() }
        pub fn both() -> Both { Both(Name(String::new()), Vec::new()) }";
    let all = good(&[("twice", source)], "");
    assert!(all.has("twice", "names") && all.has("twice", "both"), "{:?}", all.skipped("twice"));
}

/// Both are `from_array`: see `trait.from.same_name` in `features.toml`.
#[test]
fn two_from_with_one_name() {
    let source = "
        pub struct Color(pub(crate) u32);
        impl From<[u8; 3]> for Color { fn from(x: [u8; 3]) -> Color { Color(x[0].into()) } }
        impl From<[u8; 4]> for Color { fn from(x: [u8; 4]) -> Color { Color(x[3].into()) } }";
    let all = good(&[("color", source)], "");
    assert_eq!(all.functions("color"), ["Color.from_array"]);
}

/// `{:#}` and `{:.3}` of Rust have nothing in Blood: see `trait.display.options` in `features.toml`.
#[test]
fn one_text_of_a_display() {
    let source = "
        pub struct Shown(pub(crate) f64);
        impl Shown { pub fn new() -> Shown { Shown(1.0) } }
        impl std::fmt::Display for Shown {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                if f.alternate() { f.write_str(\"long\") } else { self.0.fmt(f) }
            }
        }";
    let all = good(&[("shown", source)], "");
    assert_eq!(all.functions("shown"), ["Shown.to_string", "Shown.new"]);
}

/// What a function writes into a text that it was given by value would be lost. An address is only read.
#[test]
fn a_text_that_would_be_written_to() {
    let source = "
        pub trait Write { fn write_str(&mut self, x: &str); }
        impl Write for String { fn write_str(&mut self, x: &str) { self.push_str(x) } }
        impl<W: Write> Write for &mut W { fn write_str(&mut self, x: &str) { (**self).write_str(x) } }
        pub trait More: Write {}
        impl More for String {}
        pub trait Address { fn host(&self) -> String; }
        impl Address for String { fn host(&self) -> String { self.clone() } }
        pub fn print<W: Write>(x: u8, mut to: W) { to.write_str(&x.to_string()) }
        pub fn print_more<W: More>(mut to: W) { to.write_str(\"more\") }
        pub fn host<A: Address>(x: A) -> String { x.host() }";
    let all = good(&[("writes", source)], "");
    assert!(all.has("writes", "host"), "{:?}", all.skipped("writes"));
    for (name, of) in [("print", "Write"), ("print_more", "More")] {
        assert!(!all.has("writes", name), "`{name}`");
        assert!(all.why("writes", name).contains(of), "{}", all.why("writes", name));
    }
}

/// A trait that a crate has for every type with some bounds gives its methods to the types that meet them.
#[test]
fn blanket_impls() {
    let source = "
        use std::fmt::{self, Display};
        pub struct Name(String);
        impl Name { pub fn new() -> Name { Name(String::new()) } }
        impl Display for Name { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) } }
        pub struct Mute(u8);
        impl Mute { pub fn new() -> Mute { Mute(1) } }
        pub struct Bag<T>(Vec<T>);
        impl<T> Bag<T> { pub fn new() -> Self { Bag(Vec::new()) } pub fn add(&mut self, x: T) { self.0.push(x) } }
        impl Display for Bag<String> { fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) } }
        pub trait Loud { fn loud(&self) -> String; }
        impl<T: Display> Loud for T { fn loud(&self) -> String { self.to_string() } }

        pub trait Styled { type Item; fn styled(self, by: u8) -> Self::Item; }
        impl Styled for Name { type Item = Name; fn styled(self, _: u8) -> Name { self } }
        impl Styled for Mute { type Item = Name; fn styled(self, _: u8) -> Name { Name::new() } }
        pub trait Stylize<'a, T>: Sized { fn red(self) -> T; fn on(self, by: &'a str) -> T; }
        impl<'a, T, U: Styled<Item = T>> Stylize<'a, T> for U {
            fn red(self) -> T { self.styled(1) }
            fn on(self, by: &'a str) -> T { self.styled(by.len() as u8) }
        }

        pub trait Turns<T> { fn turn(&self, x: T) -> u8; }
        impl<T, U: Display> Turns<T> for U { fn turn(&self, _: T) -> u8 { 1 } }";
    let all = good(&[("blankets", source)], "");
    for name in ["Name.loud", "Name.red", "Name.on", "Mute.red", "Mute.on"] {
        assert!(all.has("blankets", name), "no `{name}`: {:?}", all.skipped("blankets"));
    }
    assert_eq!(all.function("blankets", "Mute.red")["result"]["name"].str(), "Name");
    assert_eq!(all.why("blankets", "Name::turn"), "is of the trait `Turns`, and nothing says with which types Blood could use that");
    assert_eq!(all.why("blankets", "Bag::loud"), "is of the trait `Loud`, which the type has for some lifetimes or parameters only");
    // These types do not have the traits in Rust either.
    for item in ["Mute::loud", "Mute::turn", "Bag::red"] {
        assert!(!all.has("blankets", &item.replace("::", ".")) && all.reason("blankets", item).is_none(), "`{item}`");
    }
}

/// What a crate shows of two others is its own, a trait and the types that have it as well.
#[test]
fn blanket_impls_of_what_is_shown() {
    let traits = "
        pub trait Styled { type Item; fn styled(self, by: u8) -> Self::Item; }
        pub trait Stylize<'a, T>: Sized { fn red(self) -> T; }
        impl<'a, T, U: Styled<Item = T>> Stylize<'a, T> for U { fn red(self) -> T { self.styled(1) } }
        pub trait Twice: Sized { fn twice(self) -> (Self, Self); }
        impl<T: Clone> Twice for T { fn twice(self) -> (T, T) { (self.clone(), self) } }";
    let types = "
        #[derive(Clone)] pub struct Text(String);
        impl Text { pub fn new() -> Text { Text(String::new()) } }
        impl looks::Styled for Text { type Item = Text; fn styled(self, _: u8) -> Text { self } }";
    let crates = [("looks", traits), ("texts", types), ("front", "pub use {looks::{Styled, Stylize, Twice}, texts::Text};")];
    let all = good(&crates, "looks: -\ntexts: -");
    for name in ["Text.red", "Text.twice"] {
        assert!(all.has("front", name), "no `{name}`: {:?}", all.skipped("front"));
    }
    // Here the trait is of one crate and the type of another.
    let all = good(&crates, "");
    for name in ["Stylize", "Twice"] {
        let why = all.why("texts", &format!("Text::{name}"));
        assert_eq!(why, "is a trait that the crate `looks` has for all types of a kind, and only its own types get the methods");
    }
    assert!(!all.has("texts", "Text.red") && !all.has("texts", "Text.twice"));
    let refused = import(&crates, "texts: \"require\": [\"Text.red\"]");
    assert!(refused.stderr.contains("`Text.red`") && refused.stderr.contains("the crate `looks`"), "{}", refused.stderr);
}

/// The user can change nothing in the crate, so no reason says how to. Nor does one have the driver's own names in it.
#[test]
fn reasons_give_no_advice() {
    let source = "
        pub struct Link<T>(pub Inner<T>);
        pub struct Inner<T>(T);
        impl<T> Link<T> { pub fn new(x: T) -> Self { Link(Inner(x)) } }
        pub struct Names(Vec<String>);
        impl Names { pub fn new() -> Names { Names(Vec::new()) } pub fn all(&self) -> &[String] { &self.0 } }
        pub fn first(x: &&str) -> usize { x.len() }
        pub fn pairs(x: u8) -> (impl Iterator<Item = u8>, u8) { ([x].into_iter(), x) }
        pub fn no_one<F: Fn()>() -> u8 { 1 }
        pub fn pointer(f: fn(u8)) { f(1) }
        pub struct Held<'a>(&'a u8);
        impl<'a> Held<'a> { pub fn of(x: &'a [u8]) -> Held<'a> { Held(&x[0]) } }
        pub fn linked<'a>(f: &'a dyn Fn(), x: &Held<'a>) -> u8 { f(); *x.0 }
        pub fn lends(f: impl Fn() -> u8) -> impl Iterator<Item = u8> { std::iter::once(f()) }
        pub type Linked = Box<dyn for<'a> Fn(&'a mut Held<'a>) -> u8>;
        pub fn nowhere<'a>(f: impl Fn() -> u8) -> Held<'a> { f(); Held(&1) }
        pub struct Mute;
        pub struct Silent(Box<Mute>);
        pub fn fails() -> Result<u8, Silent> { Ok(1) }
        pub fn fails_too() -> Result<u8, (Silent, *const u8)> { Ok(1) }";
    let all = good(&[("advice", source)], "");
    for item in ["pairs", "no_one", "linked", "lends", "nowhere", "Linked::call"] {
        let why = all.why("advice", item);
        let advice = ["return", "leave out", ": take", "without the", "leave it out", "write", "add `", "implement"];
        assert!(!advice.iter().any(|word| why.contains(word)), "{why}");
    }
}

/// [`import`] looks at the words of every reason. These are the ones that the other tests do not meet.
#[test]
fn reasons_are_for_the_user() {
    let source = "
        use std::collections::HashMap;
        pub mod other { pub struct Far<T>(pub(crate) T); }
        struct Secret(u8);
        pub struct Object(Vec<u8>);
        impl Object { pub fn new() -> Object { Object(Vec::new()) } }
        #[non_exhaustive] pub enum Open { A, B(Object) }
        #[repr(packed)] pub struct Packed { pub a: u8, pub b: String }
        pub struct Fields { pub a: u8, pub b: Object }
        #[derive(Clone, Copy)] pub struct Loose { pub a: u8, pub b: u64, pub c: u8 }
        pub fn objects() -> Vec<Object> { Vec::new() }
        pub fn table(x: HashMap<u8, Object>) { drop(x) }
        pub fn walk() -> impl Iterator<Item = u8> { [1, 2].into_iter() }
        pub fn far() -> other::Far<u8> { other::Far(1) }
        pub unsafe fn raw(x: *const u8) -> u8 { unsafe { *x } }
        pub fn pointer(x: *const u8) -> bool { x.is_null() }
        pub fn packed(x: Vec<Packed>) -> usize { x.len() }
        pub fn loose(x: &[Loose]) -> usize { x.len() }
        pub fn change(x: &mut Fields, y: &mut Loose) { x.a = y.a }
        pub fn sized<const N: usize>(x: [u8; N]) -> usize { x.len() }
        pub fn pick<T: std::str::FromStr>() -> Option<T> { None }
        pub fn twice<T: Fn(u8) -> u8>(a: T, b: T) -> u8 { a(b(1)) }
        pub fn future() -> impl Future<Output = u8> { async { 1 } }
        pub struct Table<const N: usize>([u8; N]);
        pub type Any<T> = Result<T, Object>;
        pub type Callback = Box<dyn Fn(Box<dyn Fn()>) + Send>;
        pub use std::collections::BTreeMap;
        pub use Open::A;";
    let all = good(&[("says", source)], "");
    let items = ["walk", "raw", "packed", "sized", "pick", "future", "Table", "Callback::call"];
    for item in items {
        assert!(!all.why("says", item).is_empty());
    }
    assert_eq!(all.why("says", "future"), "gives a future, which an import can't wait for yet");
    assert!(all.why("says", "walk").ends_with("which has no name in Blood"), "{}", all.why("says", "walk"));
}

/// Where an item of [`nothing_is_silent`] has to be.
enum Told {
    There,
    /// In `skipped`, under this name, with this in its reason.
    As(String, String),
    /// Nowhere, and this is why nobody has to miss it.
    Silent(&'static str),
}

/// One of each kind of public item, for the crate that calls itself `p`, in small letters, and `P`.
fn one_of_each(p: &str) -> String {
    let text = "
        pub struct PThing(u8);
        impl PThing { pub fn new() -> PThing { PThing(1) } }
        pub enum PKind { PFirst, PSecond }
        pub union PUnion { pub a: u8, pub b: i8 }
        pub fn p_free() -> u8 { 1 }
        pub async fn p_later() -> u8 { 1 }
        pub const P_CONST: u8 = 1;
        pub static P_STATIC: u8 = 1;
        pub type PNumber = u32;
        pub type PMany<T> = Vec<T>;
        #[macro_export] macro_rules! p_macro { () => {} }
        unsafe extern \"C\" { pub fn p_abs(x: i32) -> i32; }

        pub trait PHas {
            const P_HAS: u8;
            type POf;
            fn p_has(&self) -> u8;
            fn p_given(&self) -> u8 { 1 }
            fn p_make() -> u8 { 1 }
            #[doc(hidden)] fn p_hidden(&self) -> u8 { 1 }
            #[doc(hidden)] const P_HIDDEN: u8 = 1;
            fn __p_raw(&self) -> u8 { 1 }
        }
        pub trait POnly { const P_ONLY: u8; }
        pub trait PWith<T> { fn p_with(&self, x: T) -> u8; }
        pub trait PSome { const P_SOME: u8 = 1; fn p_some(&self) -> u8 { 1 } }
        pub trait PLent { const P_LENT: u8 = 1; fn p_lent(self) -> u8; }
        pub trait PNobody { const P_NOBODY: u8; fn p_nobody(&self) -> u8; }
        pub trait PAll { const P_ALL: u8; type PAllOf; fn p_all(&self) -> u8 { 1 } }
        impl<T: std::fmt::Display> PAll for T { const P_ALL: u8 = 1; type PAllOf = u8; }
        pub trait PRef { const P_REF: u8 = 1; fn p_ref(&self) -> u8 { 1 } }
        impl<T: std::fmt::Display> PRef for &T {}
        pub trait PMut { fn p_mut(&mut self) -> u8 { 1 } }
        impl<T: std::fmt::Display> PMut for &mut T {}
        #[doc(hidden)] pub trait PSecret { fn p_secret(&self) -> u8 { 1 } }
        impl<T: std::fmt::Display> PSecret for T {}
        mod kept { pub trait PKept { fn p_kept(&self) -> u8 { 1 } } impl<T: std::fmt::Display> PKept for T {} }
        pub use kept::PKept as __PKept;";
    let big = p[..1].to_uppercase() + &p[1..];
    // The names of constants first, then those of types, then those in small letters.
    let text = text.replace("__PKept", &format!("__{big}Kept")).replace("__p_raw", &format!("__{p}_raw"));
    let mut out = String::new();
    let mut before = ' ';
    let letters: Vec<char> = text.chars().collect();
    for (i, c) in letters.iter().enumerate() {
        let next = letters.get(i + 1).copied().unwrap_or(' ');
        let is_start = !before.is_alphanumeric() && before != '_';
        match c {
            'P' if is_start && next == '_' => out += &p.to_uppercase(),
            'P' if is_start && next.is_uppercase() => out += &big,
            'p' if is_start && next == '_' => out += p,
            _ => out.push(*c),
        }
        before = *c;
    }
    out
}

/// Every kind of public item in every place it can stand is there or has an entry, and `require` finds the same. What is in
/// neither is so on purpose, and each such case is named here.
#[test]
fn nothing_is_silent() {
    let has = |p: &str, at: &str| {
        let (big, all) = (p[..1].to_uppercase() + &p[1..], p.to_uppercase());
        format!("
            impl {at}{big}Has for Thing {{ const {all}_HAS: u8 = 1; type {big}Of = u8; fn {p}_has(&self) -> u8 {{ 1 }} }}
            impl {at}{big}Only for Thing {{ const {all}_ONLY: u8 = 1; }}
            impl {at}{big}With<u8> for Thing {{ fn {p}_with(&self, _: u8) -> u8 {{ 1 }} }}
            impl {at}{big}Some for Bag<String> {{}}
            impl {at}{big}Lent for &Thing {{ fn {p}_lent(self) -> u8 {{ 1 }} }}")
    };
    let own = one_of_each("own")
        + &has("own", "")
        + &has("near", "near::")
        + &has("far", "far::")
        + "
        use std::fmt;
        #[derive(Clone, Debug)] pub struct Thing(u8);
        impl Thing {
            pub const SIZE: u8 = 1;
            #[doc(hidden)] pub const HIDDEN: u8 = 1;
            pub fn new() -> Thing { Thing(1) }
            pub fn wide(&self) -> &'static dyn std::any::Any { &1u8 }
            #[doc(hidden)] pub fn hidden(&self) {}
            pub fn __raw(&self) {}
            #[allow(dead_code)] fn private(&self) {}
        }
        impl fmt::Display for Thing { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(\"x\") } }
        impl Iterator for Thing { type Item = u8; fn next(&mut self) -> Option<u8> { None } }
        impl From<u8> for Thing { fn from(x: u8) -> Thing { Thing(x) } }
        impl From<Thing> for String { fn from(_: Thing) -> String { String::new() } }
        impl PartialEq<Thing> for str { fn eq(&self, _: &Thing) -> bool { true } }
        pub struct Lent(Vec<u8>);
        impl Lent { pub fn new() -> Lent { Lent(Vec::new()) } }
        impl fmt::Display for &Lent { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(\"x\") } }
        impl std::hash::Hash for &Lent { fn hash<H: std::hash::Hasher>(&self, _: &mut H) {} }
        pub struct Bag<T>(Vec<T>);
        impl<T> Bag<T> { pub fn new() -> Self { Bag(Vec::new()) } }
        impl Bag<String> { pub const TEXTS: u8 = 1; pub fn texts(&self) -> u8 { 1 } }
        pub mod again { pub use crate::{OwnThing, own_free, OWN_CONST, OwnHas}; }
        pub mod of_near { pub use near::{NearThing, NearKind::NearFirst, NearUnion, near_free, NEAR_CONST, NEAR_STATIC, NearNumber, near_macro, NearHas}; }
        pub mod of_far {
            pub use far::{FarThing, FarKind, FarKind::FarFirst, FarUnion, far_free, far_later, FAR_CONST, FAR_STATIC, FarNumber, FarMany, far_macro, far_abs};
        }
        pub mod of_std {
            pub use std::{alloc::Layout, collections::BTreeMap, f64::consts::PI, io::Read, mem::swap, net::AddrParseError, primitive::u16, process::id, println};
        }";
    let crates = [("far", &*one_of_each("far")), ("near", &*one_of_each("near")), ("own", &*own)];
    let mut wanted: Vec<(&str, String, Told)> = Vec::new();
    let mut want = |krate: &'static str, item: &str, told: Told| wanted.push((krate, item.to_string(), told));
    let why = |item: &str, reason: &str| Told::As(item.to_string(), reason.to_string());
    let hidden = "it is `#[doc(hidden)]` or internal by its name";

    // What modules have.
    let free = |want: &mut dyn FnMut(&'static str, &str, Told), krate: &'static str, at: &str, p: &str| {
        let (big, all) = (p[..1].to_uppercase() + &p[1..], p.to_uppercase());
        for name in [format!("{big}Thing"), format!("{big}Thing::new"), format!("{big}Kind"), format!("{p}_free")] {
            want(krate, &format!("{at}{name}"), Told::There);
        }
        for (name, reason) in [
            (format!("{big}Union"), "is a union"),
            (format!("{p}_later"), "is `async`"),
            (format!("{all}_CONST"), "is a constant"),
            (format!("{all}_STATIC"), "is a `static`"),
            (format!("{big}Number"), "is another name for `u32`"),
            (format!("{big}Many"), "open parameters"),
            (format!("{p}_macro"), "is a macro"),
            (format!("{p}_abs"), "is `unsafe`"),
        ] {
            want(krate, &format!("{at}{name}"), why(&format!("{at}{name}"), reason));
        }
    };
    free(&mut want, "near", "", "near");
    free(&mut want, "own", "", "own");
    free(&mut want, "own", "of_far::", "far");
    want("own", "of_far::FarFirst", why("of_far::FarFirst", "is a variant"));
    for name in ["OwnThing", "own_free", "OWN_CONST", "OwnHas"] {
        want("own", &format!("again::{name}"), why(&format!("again::{name}"), "is there as"));
    }
    for name in ["NearThing", "NearUnion", "near_free", "NEAR_CONST", "NEAR_STATIC", "NearNumber", "near_macro", "NearHas"] {
        want("own", &format!("of_near::{name}"), why(&format!("of_near::{name}"), "is there as"));
    }
    want("own", "of_near::NearFirst", why("of_near::NearFirst", "is a variant"));
    for name in ["Layout", "id", "swap"] {
        want("own", &format!("of_std::{name}"), Told::There);
    }
    for (name, reason) in [
        ("BTreeMap", "standard library"),
        ("PI", "is a constant"),
        ("Read", "is a trait of Rust's standard library"),
        ("u16", "is another name for `u16`"),
        ("println", "is a macro"),
    ] {
        want("own", &format!("of_std::{name}"), why(&format!("of_std::{name}"), reason));
    }

    // What the type has by itself.
    want("own", "Thing::new", Told::There);
    for (name, reason) in [("Thing::SIZE", "is a constant"), ("Thing::wide", "dyn std::any::Any"), ("Bag::texts", "only"), ("Bag::TEXTS", "is a constant")] {
        want("own", name, why(name, reason));
    }
    for name in ["Thing::hidden", "Thing::HIDDEN", "Thing::__raw"] {
        want("own", name, Told::Silent(hidden));
    }
    want("own", "Thing::private", Told::Silent("it is private"));

    // What it has from the traits of a crate that is in the list.
    for (krate, p) in [("own", "own"), ("near", "near")] {
        let (big, all) = (p[..1].to_uppercase() + &p[1..], p.to_uppercase());
        // The definitions.
        for name in ["Has", "Only", "With", "Some", "Lent", "All", "Ref", "Mut"] {
            want(krate, &format!("{big}{name}"), why(&format!("{big}{name}"), "its methods are at the types that have it"));
        }
        for name in [format!("{big}Nobody"), format!("{big}Nobody::{p}_nobody"), format!("{big}Nobody::{all}_NOBODY")] {
            want(krate, &name, why(&format!("{big}Nobody"), "is a trait, and no type of the import has it"));
        }
        want(krate, &format!("{big}Has::{p}_has"), why(&format!("{big}Has"), "is a trait"));
        want(krate, &format!("{big}Secret"), Told::Silent(hidden));
        want(krate, &format!("__{big}Kept"), Told::Silent(hidden));
        // What the types have from them.
        for name in ["has", "given", "make", "with", "lent"] {
            want("own", &format!("Thing::{p}_{name}"), Told::There);
        }
        for name in ["HAS", "ONLY", "LENT"] {
            want("own", &format!("Thing::{all}_{name}"), why(&format!("Thing::{all}_{name}"), "is a constant"));
        }
        want("own", &format!("Thing::{big}Of"), why(&format!("Thing::{big}Of"), "is a type inside a trait"));
        want("own", &format!("Bag::{p}_some"), why(&format!("Bag::{p}_some"), "for some lifetimes or parameters only"));
        want("own", &format!("Bag::{all}_SOME"), why(&format!("Bag::{all}_SOME"), "is a constant"));
        for name in [format!("{p}_ref"), format!("{p}_mut")] {
            want("own", &format!("Thing::{name}"), why(&format!("Thing::{name}"), "only a borrow of the type has"));
        }
        want("own", &format!("Thing::{all}_REF"), why(&format!("Thing::{all}_REF"), "is a constant"));
        for name in [format!("{p}_hidden"), format!("{all}_HIDDEN"), format!("__{p}_raw"), format!("{p}_secret"), format!("{p}_kept")] {
            want("own", &format!("Thing::{name}"), Told::Silent(hidden));
        }
    }
    want("own", "Thing::own_all", Told::There);
    want("own", "Thing::OWN_ALL", why("Thing::OWN_ALL", "is a constant"));
    want("own", "Thing::OwnAllOf", why("Thing::OwnAllOf", "is a type inside a trait"));
    for name in ["near_all", "NEAR_ALL", "NearAllOf"] {
        want("own", &format!("Thing::{name}"), why("Thing::NearAll", "the crate `near` has for all types of a kind"));
    }

    // The same from those of a crate that is not in the list: one entry for each trait.
    let add = "is a trait of the crate `far`: add `far` to `crates`";
    for (of, names) in [
        ("FarHas", &["far_has", "far_given", "far_make", "FAR_HAS", "FarOf"][..]),
        ("FarOnly", &["FAR_ONLY"]),
        ("FarWith", &["far_with"]),
        ("FarLent", &["far_lent", "FAR_LENT"]),
    ] {
        for name in names {
            want("own", &format!("Thing::{name}"), why(&format!("Thing::{of}"), add));
        }
    }
    for name in ["far_some", "FAR_SOME"] {
        want("own", &format!("Bag::{name}"), why("Bag::FarSome", "for some lifetimes or parameters only"));
    }
    for name in ["far_all", "FAR_ALL", "FarAllOf"] {
        want("own", &format!("Thing::{name}"), why("Thing::FarAll", "the crate `far` has for all types of a kind"));
    }
    for (of, name) in [("FarRef", "far_ref"), ("FarRef", "FAR_REF"), ("FarMut", "far_mut")] {
        want("own", &format!("Thing::{name}"), why(&format!("Thing::{of}"), "only a borrow of the type has"));
    }
    for name in ["far_hidden", "FAR_HIDDEN", "__far_raw", "far_secret", "far_kept", "FarSecret", "FarKept"] {
        want("own", &format!("Thing::{name}"), Told::Silent(hidden));
    }

    // And from those of the standard library.
    for name in ["next", "nth", "from", "to_string", "to_debug", "duplicate"] {
        want("own", &format!("Thing::{name}"), Told::There);
    }
    want("own", "Thing::map", why("Thing::Iterator", "`map`"));
    want("own", "Thing::fmt", Told::Silent("it is `to_string` and `to_debug`"));
    want("own", "Thing::From", why("Thing::From", "`String` has with this type"));
    want("own", "Thing::PartialEq", why("Thing::PartialEq", "`str` has with this type"));
    for name in ["to_string", "hash"] {
        want("own", &format!("Lent::{name}"), why(&format!("Lent::{name}"), "only a borrow of the type has"));
    }
    want("own", "Thing::clone_from", Told::Silent("it follows from `duplicate`"));
    want("own", "Thing::Item", Told::Silent("the methods of a trait of std say what it is"));
    for name in ["into", "try_into", "try_from", "to_owned", "borrow", "borrow_mut", "type_id", "into_iter"] {
        want("own", &format!("Thing::{name}"), Told::Silent("std has it for all types, and another trait is behind it"));
    }

    want("own", "of_std::AddrParseError::own_all", Told::There);
    for name in ["far_all", "FAR_ALL", "far_ref", "own_ref", "OWN_REF", "own_mut"] {
        want("own", &format!("of_std::AddrParseError::{name}"), Told::Silent("nobody looks for it at a type of std"));
    }

    let all = good(&crates, "far: -");
    let is_there = |krate: &str, item: &str| {
        let name = item.replace("::", ".");
        all.has(krate, &name) || all.types(krate).contains(&&*name)
    };
    let mut wrong = Vec::new();
    for (krate, item, told) in &wanted {
        let found = match told {
            Told::There => is_there(krate, item),
            Told::As(by, reason) => !is_there(krate, item) && all.reason(krate, by).is_some_and(|why| why.contains(reason)),
            Told::Silent(_) => !is_there(krate, item) && all.reason(krate, item).is_none(),
        };
        if !found {
            let by = if let Told::As(by, _) = told { by } else { item };
            let want = match told {
                Told::There => "there".to_string(),
                Told::As(_, reason) => format!("left out: {reason}"),
                Told::Silent(why) => format!("silent: {why}"),
            };
            let is = if is_there(krate, item) { "there".to_string() } else { format!("{:?}", all.reason(krate, by)) };
            wrong.push(format!("`{krate}::{item}` should be {want}, and is {is}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // `require` says the same of each.
    let names = |of: &str| {
        let all = wanted.iter().filter(|(krate, _, told)| *krate == of && !matches!(told, Told::There));
        all.map(|(_, item, _)| format!("\"{}\"", item.replace("::", "."))).collect::<Vec<_>>().join(", ")
    };
    let more = format!("far: -\nnear: \"require\": [{}]\nown: \"require\": [{}]", names("near"), names("own"));
    let refused = import(&crates, &more);
    assert_eq!(refused.code, REFUSED, "{}", refused.stderr);
    for (krate, item, told) in &wanted {
        let path = item.replace("::", ".");
        let message = match told {
            Told::There => continue,
            Told::As(..) => format!("`{path}` of the crate `{krate}` is required, and cannot be there: "),
            Told::Silent(_) => format!("the crate `{krate}` has no `{path}`, which is required"),
        };
        let line = refused.stderr.lines().find(|line| line.contains(&message));
        let Some(line) = line else {
            wrong.push(format!("no `{message}`"));
            continue;
        };
        if let Told::As(_, reason) = told
            && !line.contains(reason)
        {
            wrong.push(format!("no `{reason}` in `{line}`"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// With the crate of the trait in the list, its methods are there, as the reason promises.
#[test]
fn methods_of_a_trait_of_a_crate_that_is_not_there() {
    let source = "pub struct Dog(u8); impl Dog { pub fn new() -> Dog { Dog(1) } } impl walks::Walks for Dog { fn walk(&self) -> u8 { 1 } }";
    let crates = [("walks", "pub trait Walks { const LEGS: u8 = 4; fn walk(&self) -> u8; }"), ("dogs", source)];
    let alone = good(&crates, "walks: -");
    assert_eq!(alone.why("dogs", "Dog::Walks"), "is a trait of the crate `walks`: add `walks` to `crates`");
    let refused = import(&crates, "walks: -\ndogs: \"require\": [\"Dog.walk\"]");
    assert_eq!(refused.code, REFUSED);
    let message = "`Dog.walk` of the crate `dogs` is required, and cannot be there: is a trait of the crate `walks`: add `walks` to `crates`";
    assert!(refused.stderr.contains(message), "{}", refused.stderr);
    let both = good(&crates, "");
    assert!(both.has("dogs", "Dog.walk") && both.reason("dogs", "Dog::Walks").is_none());
    assert_eq!(both.why("dogs", "Dog::LEGS"), "is a constant, and Blood gets types and functions only");
}

/// Two crates can have a trait of one name, and each has its own methods. A crate that only another one shows is not the one
/// to add.
#[test]
fn two_traits_of_one_name_that_are_not_there() {
    let crates = [
        ("walks", "pub trait Goes { fn walk(&self) -> u8 { 1 } }"),
        ("swims_core", "#[doc(hidden)] pub mod inside { pub trait Goes { fn swim(&self) -> u8 { 1 } } }"),
        ("swims", "pub use swims_core::inside::Goes;"),
        ("dogs", "pub struct Dog(u8); impl Dog { pub fn new() -> Dog { Dog(1) } } impl walks::Goes for Dog {} impl swims::Goes for Dog {}"),
    ];
    let refused = import(&crates, "walks: -\nswims_core: -\nswims: -\ndogs: \"require\": [\"Dog.walk\", \"Dog.swim\"]");
    assert_eq!(refused.code, REFUSED);
    for (method, krate) in [("walk", "walks"), ("swim", "swims")] {
        let message = format!("`Dog.{method}` of the crate `dogs` is required, and cannot be there: is a trait of the crate `{krate}`: add `{krate}` to `crates`");
        assert!(refused.stderr.contains(&message), "{}", refused.stderr);
    }
}
