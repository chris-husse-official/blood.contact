//! What a body may assume about lifetimes, and what holds for some of them only. Each refused function here could keep
//! what Blood lends it for one call, without `unsafe`.

mod common;

use common::json::Json;
use common::*;

const TYPES: &str = "
    use std::cell::Cell;
    use std::marker::PhantomData;
    std::thread_local!(static KEPT: Cell<&'static str> = Cell::new(\"\"));
    #[blood::visible] pub struct Held<'a>(Cell<&'a str>);
    #[blood::visible] pub struct Shared<'a>(std::rc::Rc<Cell<&'a str>>);
    #[blood::visible] pub struct Forever<'a>(&'a str) where 'a: 'static;
    #[blood::visible] pub struct Pair<'l, 's>(&'s &'l str);
    #[blood::visible] pub struct Keep<'l, 's>(Cell<&'s str>, PhantomData<&'s &'l str>);
    pub struct Of<'a, T>(&'a str, T) where 'a: 'static;
    #[blood::expose] pub type OfByte<'a> = Of<'a, u8>;
";

fn view(source: &str) -> Json {
    let dir = fresh_dir("lifetimes");
    let out = compile(&dir, "good", &[], &format!("{TYPES}{source}"));
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

fn refused(source: &str, want: &[&str]) {
    let out = compile(&fresh_dir("lifetimes"), "bad", &[], &format!("{TYPES}{source}"));
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

/// Why Blood does not get `item`.
fn reason<'a>(view: &'a Json, item: &str) -> &'a str {
    let skipped = view["skipped"].list().iter().find(|s| s["item"].str() == item);
    skipped.unwrap_or_else(|| panic!("`{item}` is not skipped in {view:?}"))["reason"].str()
}

/// A method may also rely on what makes the type of its `impl` one.
#[test]
fn lifetimes_that_an_impl_links() {
    for source in [
        "impl<'b> Forever<'b> { pub fn keep(y: &'b str) { KEPT.set(y) } }",
        "#[blood::visible] pub enum Way<'a> where 'a: 'static { A(&'a str) }
         impl<'b> Way<'b> { pub fn keep(y: &'b str) -> bool { KEPT.set(y); true } }",
    ] {
        refused(source, &["keep`", "`'b`", "outlives", "'static"]);
    }
    // Under a `pub type`, the method is left out.
    for of in ["<'b> Of<'b, u8>", "<'b, T> Of<'b, T>"] {
        let view = view(&format!("impl{of} {{ pub fn keep(y: &'b str) {{ KEPT.set(y) }} }}"));
        assert!(reason(&view, "OfByte::keep").contains("outlives `'static`"), "{of}");
    }
    let pair = "impl<'l, 's> Pair<'l, 's> { pub fn keep(x: &Shared<'s>, y: &'l str) { x.0.set(y) } }";
    refused(pair, &["`Pair::keep`", "`'l`", "outlives", "`'s`"]);
}

/// The type of one parameter can say it, and then the body may do it to another one.
#[test]
fn lifetimes_that_one_parameter_links_for_another() {
    let forever = "#[blood::visible] pub fn f<'b>(y: &'b str, x: &Forever<'b>) { KEPT.set(y) }";
    refused(forever, &["`f`", "`'b`", "outlives", "'static"]);
    let keep = "#[blood::visible] pub fn f<'l, 's>(y: &'l str, x: &Keep<'l, 's>) { x.0.set(y) }";
    refused(keep, &["`f`", "`y`", "`x`", "`'l`"]);
    let third =
        "#[blood::visible] pub fn f<'l, 's>(y: &'l str, p: &Pair<'l, 's>, x: &Shared<'s>) { x.0.set(y) }";
    refused(third, &["`f`", "`'s`"]);
}

/// What an object has room for, and nothing else has, Blood can keep an owner for.
#[test]
fn borrows_that_an_object_keeps() {
    let view = view(
        "#[blood::visible] pub struct Reader<'a> { rest: &'a str }
         #[blood::visible] pub fn same<'a>(x: &mut Reader<'a>, y: &'a str) { x.rest = y }
         #[blood::visible] pub fn longer<'a, 'b: 'a>(x: &mut Reader<'a>, n: u8, y: &'b str) { x.rest = y }
         #[blood::visible] pub fn other<'a>(x: &mut Reader<'a>, y: &Reader<'a>) { x.rest = y.rest }
         #[blood::visible] pub fn cell<'a>(x: &Held<'a>, y: &'a str) { x.0.set(y) }
         #[blood::visible] pub fn by_pair<'l, 's>(y: &'l str, p: &Pair<'l, 's>, x: &Held<'s>) { x.0.set(y) }
         #[blood::visible] pub fn swap<'a>(x: &mut Reader<'a>, y: &mut Reader<'a>) { std::mem::swap(x, y) }
         #[blood::visible] pub fn apart(x: &mut Reader<'_>, y: &str) {}
         #[blood::visible] pub fn gone<'a>(x: Held<'a>, y: &'a str) { x.0.set(y) }",
    );
    for (name, keeps) in [
        ("same", r#"[{"param": 0, "lifetime": 0, "from": [{"param": 1}]}]"#),
        ("longer", r#"[{"param": 0, "lifetime": 0, "from": [{"param": 2}]}]"#),
        ("other", r#"[{"param": 0, "lifetime": 0, "from": [{"param": 1, "lifetime": 0}]}]"#),
        ("cell", r#"[{"param": 0, "lifetime": 0, "from": [{"param": 1}]}]"#),
        (
            "by_pair",
            r#"[{"param": 2, "lifetime": 0, "from": [{"param": 0}, {"param": 1, "lifetime": 0}, {"param": 1, "lifetime": 1}]}]"#,
        ),
        (
            "swap",
            r#"[{"param": 0, "lifetime": 0, "from": [{"param": 1, "lifetime": 0}]}, {"param": 1, "lifetime": 0, "from": [{"param": 0, "lifetime": 0}]}]"#,
        ),
    ] {
        assert_eq!(view["functions"].find("name", name)["keeps"], Json::parse(keeps), "{name}");
    }
    for name in ["apart", "gone"] {
        assert!(!view["functions"].find("name", name).keys().contains(&"keeps"), "{name}");
    }
}

/// What is not there any more after the call, or what somebody could still change, cannot be kept.
#[test]
fn what_an_object_cannot_keep() {
    for (parameter, want) in [
        ("&'a mut [u8]", "`&mut` slice"),
        ("&'a [&'a str]", "crosses as a copy"),
        ("&'a String", "crosses as a copy"),
    ] {
        let function = format!(
            "#[blood::visible] pub struct Any<'a>(Option<&'a u8>);
             #[blood::visible] pub fn f<'a>(x: &mut Any<'a>, y: {parameter}) {{}}"
        );
        refused(&function, &["`f`", "`x` can keep a borrow for `'a` from `y`", want]);
    }
}

/// The lists of an error follow those of the result.
#[test]
fn errors_that_borrow() {
    let view = view(
        "#[blood::visible] pub struct Lent<'a>(&'a str);
         #[blood::visible] pub fn one(x: &str) -> Result<u8, Lent<'_>> { Ok(1) }
         #[blood::visible] pub fn both<'a, 'x>(x: &'x str, y: &'a str, z: &Lent<'a>) -> Result<Lent<'a>, (u8, &'x str)> { loop {} }
         #[blood::visible] pub fn text(x: &str) -> Result<&str, &str> { Ok(x) }",
    );
    for (name, borrows) in [
        ("one", r#"[[{"param": 0}]]"#),
        ("both", r#"[[{"param": 1}, {"param": 2, "lifetime": 0}], [{"param": 0}]]"#),
        ("text", r#"[[{"param": 0}]]"#),
    ] {
        assert_eq!(view["functions"].find("name", name)["borrows"], Json::parse(borrows), "{name}");
    }
}

/// A result has every source that the types allow, also if another parameter is what allows it.
#[test]
fn sources_that_another_parameter_allows() {
    let view = view(
        "#[blood::visible] pub fn f<'l, 's>(y: &'l str, p: &Pair<'l, 's>) -> &'s str { y }
         #[blood::visible] pub fn g<'x, 'l>(p: &'x Pair<'l, '_>, y: &'l str) -> &'x str { y }
         #[blood::visible] pub fn h<'l, 's>(y: &str, p: &Pair<'l, 's>) -> &'s str { p.0 }",
    );
    for (name, borrows) in [
        ("f", r#"[[{"param": 0}, {"param": 1, "lifetime": 0}, {"param": 1, "lifetime": 1}]]"#),
        ("g", r#"[[{"param": 0}, {"param": 1}]]"#),
        ("h", r#"[[{"param": 1, "lifetime": 0}, {"param": 1, "lifetime": 1}]]"#),
    ] {
        assert_eq!(view["functions"].find("name", name)["borrows"], Json::parse(borrows), "{name}");
    }
}

/// The two ways in which an `impl` can be for some lifetimes only.
fn partial(of_trait: &str, body: &str) -> [(String, &'static str); 2] {
    [
        (format!("{of_trait} for One<'static> {{ {body} }}"), "One"),
        (format!("impl<'a> {} for Two<'a, 'a> {{ {body} }}", of_trait.replacen("impl ", "", 1)), "Two"),
    ]
}

const ONE_AND_TWO: &str = "
    #[blood::visible] pub struct One<'a>(&'a str);
    #[blood::visible] pub struct Two<'a, 'b>(&'a str, &'b str);
";

/// Otherwise the text of an error could be made by code that keeps what the error borrows.
#[test]
fn errors_with_a_text_for_some_lifetimes() {
    let types = "pub struct One<'a>(&'a str); pub struct Two<'a, 'b>(&'a str, &'b str);
        #[blood::visible] pub fn one(y: &str) -> Result<(), One<'_>> { Err(One(y)) }
        #[blood::visible] pub fn two<'a, 'b>(x: &'a str, y: &'b str) -> Result<(), Two<'a, 'b>> { Err(Two(x, y)) }";
    let debug = "#[derive(Debug)] pub struct One<'a>(&'a str); #[derive(Debug)] pub struct Two<'a, 'b>(&'a str, &'b str);";
    let body = "fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(\"kept\") }";
    for name in ["Display", "Debug"] {
        for (of_trait, ty) in partial(&format!("impl std::fmt::{name}"), body) {
            let (kept, other) = types.split_at(types.find("#[blood").unwrap());
            let function = other.lines().find(|l| l.contains(&format!("{ty}<"))).unwrap();
            // It counts as one without a text, whose name Blood gets: `rust/src/lend/failed_tests.blood` reads it.
            let silent = view(&format!("{kept} {function} {of_trait}"));
            assert_eq!(silent["types"].find("name", ty)["kind"].str(), "message");
            if name == "Display" {
                // The other way to a text holds for all.
                let view = view(&format!("{debug} {function} {of_trait}"));
                assert_eq!(view["types"].find("name", ty)["kind"].str(), "message");
            }
        }
    }
}

/// None of what Blood gets from a trait comes from an `impl` that holds for some lifetimes only.
#[test]
fn traits_for_some_lifetimes() {
    let cases = [
        ("impl Iterator", "type Item = u8; fn next(&mut self) -> Option<u8> { None }", "next"),
        (
            "impl std::fmt::Display",
            "fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) }",
            "to_string",
        ),
        ("impl Clone", "fn clone(&self) -> Self { loop {} }", "duplicate"),
        ("impl PartialEq", "fn eq(&self, other: &Self) -> bool { true }", "eq"),
        ("impl std::hash::Hash", "fn hash<H: std::hash::Hasher>(&self, state: &mut H) {}", "hash"),
        ("impl Default", "fn default() -> Self { loop {} }", "default"),
        (
            "impl std::str::FromStr",
            "type Err = String; fn from_str(s: &str) -> Result<Self, String> { loop {} }",
            "from_str",
        ),
    ];
    for (of_trait, body, method) in cases {
        for (source, ty) in partial(of_trait, body) {
            let view = view(&format!("{ONE_AND_TWO} {source}"));
            assert_eq!(reason(&view, &format!("{ty}::{method}")), "its `impl` holds for some lifetimes only");
        }
    }
    let ord = |ty: &str, of: &str| {
        format!(
            "impl<'a> PartialEq for {ty} {{ fn eq(&self, _: &Self) -> bool {{ true }} }} impl<'a> Eq for {ty} {{}}
             impl<'a> PartialOrd for {ty} {{ fn partial_cmp(&self, _: &Self) -> Option<std::cmp::Ordering> {{ None }} }}
             impl<'a> Ord for {ty} {{ fn cmp(&self, _: &Self) -> std::cmp::Ordering {{ loop {{}} }} }} {of}"
        )
    };
    for (ty, name) in [("One<'static>", "One"), ("Two<'a, 'a>", "Two")] {
        let view = view(&format!("{ONE_AND_TWO} {}", ord(ty, "")));
        assert_eq!(reason(&view, &format!("{name}::cmp")), "its `impl` holds for some lifetimes only");
    }
}

/// A `pub type` names the instance for which such an `impl` holds, and no value with other lifetimes is one.
#[test]
fn a_name_for_some_lifetimes() {
    let types = "pub struct One<'a>(&'a str); pub struct Two<'a, 'b>(&'a str, &'b str);
        impl std::fmt::Display for One<'static> { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } }
        impl<'a> Clone for Two<'a, 'a> { fn clone(&self) -> Self { Two(self.0, self.1) } }
        #[blood::expose] pub type Fixed = One<'static>; #[blood::expose] pub type Same<'a> = Two<'a, 'a>;";
    let good = "#[blood::visible] pub fn fixed(x: &'static str) -> One<'static> { One(x) }
        #[blood::visible] pub fn same<'a>(x: &'a str, y: &'a str) -> Two<'a, 'a> { Two(x, y) }";
    let view = view(&format!("{types} {good}"));
    for (name, owner, borrows) in [
        ("to_string", Json::String("Fixed".into()), Json::Null),
        ("duplicate", Json::String("Same".into()), Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#)),
        ("fixed", Json::Null, Json::Null),
        ("same", Json::Null, Json::parse(r#"[[{"param": 0}, {"param": 1}]]"#)),
    ] {
        let f = view["functions"].find("name", name);
        assert_eq!((&f["owner"], &f["borrows"]), (&owner, &borrows), "{name}");
    }
    let shorter = "#[blood::visible] pub fn f(x: &str) -> One<'_> { One(x) }";
    refused(&format!("{types} {shorter}"), &["`f`", "is not `One<'static>`", "for any lifetimes"]);
    let other = "#[blood::visible] pub fn f<'a, 'b>(x: &'a str, y: &'b str) -> Two<'a, 'b> { Two(x, y) }";
    refused(&format!("{types} {other}"), &["`f`", "is not `Two<'a, 'a>`", "for any lifetimes"]);
    let whole = "pub struct One<'a>(&'a str); #[blood::expose] pub type Same<'a> = One<'a>;";
    refused(whole, &["`Same`", "mark its definition"]);
}

/// What a value may do in Blood, for the same two.
#[test]
fn marker_traits_for_some_lifetimes() {
    let types = "
        #[blood::visible] pub struct One<'a>(&'a str, *const u8);
        #[blood::visible] pub struct Two<'a, 'b>(&'a str, &'b str, *const u8);
        #[blood::visible] #[derive(Clone, Copy)] pub struct All<'a, 'b>(&'a str, &'b str, *const u8);
        unsafe impl Send for All<'_, '_> {} unsafe impl Sync for All<'_, '_> {}
        unsafe impl Send for One<'static> {} unsafe impl Sync for One<'static> {}
        unsafe impl<'a> Send for Two<'a, 'a> {} unsafe impl<'a> Sync for Two<'a, 'a> {}
        impl Clone for One<'static> { fn clone(&self) -> Self { *self } } impl Copy for One<'static> {}
        impl<'a> Clone for Two<'a, 'a> { fn clone(&self) -> Self { *self } } impl<'a> Copy for Two<'a, 'a> {}";
    let view = view(types);
    for (name, kind, says) in [("One", "object", false), ("Two", "object", false), ("All", "inline", true)] {
        let ty = view["types"].find("name", name);
        assert_eq!(ty["kind"].str(), kind, "{name}");
        assert_eq!((&ty["send"], &ty["sync"]), (&Json::Bool(says), &Json::Bool(says)), "{name}");
    }
}

/// A type that is a future for some lifetimes only is none.
#[test]
fn futures_for_some_lifetimes() {
    let run = "#[blood::block_on] pub fn block_on<F: Future>(future: F) -> F::Output { loop {} }
        pub struct One<'a>(&'a str); pub struct Two<'a, 'b>(&'a str, &'b str);";
    let body = "type Output = u8;
        fn poll(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<u8> { loop {} }";
    let [(one, _), (two, _)] = partial("impl Future", body);
    refused(
        &format!("{run} {one} #[blood::visible] pub fn f(y: &str) -> One<'_> {{ One(y) }}"),
        &["`f`", "One"],
    );
    let f = "#[blood::visible] pub fn f<'a, 'b>(x: &'a str, y: &'b str) -> Two<'a, 'b> { Two(x, y) }";
    refused(&format!("{run} {two} {f}"), &["`f`", "Two"]);
}

/// A value that is passed itself hands on what it borrows, `Copy` or not.
#[test]
fn values_that_hand_on_their_borrow() {
    let view = view("impl<'a> Held<'a> { pub fn text(self) -> &'a str { self.0.get() } }");
    let borrows = &view["functions"].find("name", "text")["borrows"];
    assert_eq!(*borrows, Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
}

/// A struct that borrows and hides nothing is made from its fields, and they are read, each for what the field is valid for.
#[test]
fn structs_with_open_fields() {
    let view = view(
        "#[blood::visible] pub struct Open<'a, 'b> { pub held: &'a Held<'a>, pub name: &'b str, pub own: Cell<u8> }
         #[blood::visible] pub struct Two<'a, 'b>(pub &'a str, pub &'b &'a str);
         #[blood::visible] pub struct Changes<'a> { pub text: &'a str, pub list: &'a mut Vec<String> }
         #[blood::visible] pub struct Always<'a>(pub &'a str) where 'a: 'static;
         #[blood::visible] pub struct Fixed<'a>(pub &'static str, pub &'a str);
         #[blood::visible] pub struct Partly<'a> { pub text: &'a str, other: u8 }
         #[blood::visible] #[non_exhaustive] pub struct Grows<'a> { pub text: &'a str }
         #[blood::visible] pub struct Ends<'a> { pub text: &'a str }
         impl Drop for Ends<'_> { fn drop(&mut self) {} }
         #[blood::visible] pub struct Named<'a> { pub new: &'a str }
         impl<'a> Named<'a> { pub fn new(n: u8) -> Self { Named { new: \"\" } } }
         pub struct Same<'a, 'b>(pub &'a str, pub &'b str);
         #[blood::expose] pub type SameTwice<'a> = Same<'a, 'a>;
         pub struct Listed<'a, T>(pub T, pub &'a str);
         #[blood::expose(methods = [f1])] pub type OnlyOne<'a> = Listed<'a, u8>;",
    );
    let has = |owner: &str| {
        let all = view["functions"].list().iter().filter(|f| f["owner"] == Json::String(owner.into()));
        all.map(|f| f["name"].str()).collect::<Vec<_>>()
    };
    // A cell is no argument and no result, and neither is what is changed through the field.
    assert_eq!(has("Open"), ["held", "name", "set_name"]);
    assert_eq!(has("Changes"), ["text", "set_text"]);
    assert_eq!(has("Two"), ["f0", "set_f0", "f1"]);
    // Blood cannot promise `'static`, and for a text that Rust keeps there is a copy.
    assert_eq!(has("Always"), [""; 0]);
    assert_eq!(has("Fixed"), ["new", "f0", "set_f0", "f1", "set_f1"]);
    for name in ["Partly", "Grows", "Ends"] {
        assert_eq!(has(name), ["text", "set_text"], "the crate makes each `{name}` itself");
    }
    assert_eq!(has("Named"), ["set_new", "new"]);
    assert_eq!(has("SameTwice"), ["new", "f0", "set_f0", "f1", "set_f1"]);
    assert_eq!(has("OnlyOne"), ["f1"]);
    let of = |owner: &str, name: &str| {
        let mut all = view["functions"].list().iter();
        let f = all.find(|f| f["owner"] == Json::String(owner.into()) && f["name"].str() == name);
        f.expect("there is one")["borrows"].clone()
    };
    assert_eq!(of("SameTwice", "new"), Json::parse(r#"[[{"param": 0}, {"param": 1}]]"#));
    assert_eq!(of("Fixed", "f0"), Json::parse("[[]]"));
    // Of a borrow of a text, Blood gets the text.
    for name in ["f0", "f1"] {
        assert_eq!(of("Two", name), Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
    }
}
