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
    let pair = "impl<'l, 's> Pair<'l, 's> { pub fn keep(x: &Held<'s>, y: &'l str) { x.0.set(y) } }";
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
        "#[blood::visible] pub fn f<'l, 's>(y: &'l str, p: &Pair<'l, 's>, x: &Held<'s>) { x.0.set(y) }";
    refused(third, &["`f`", "`'s`"]);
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
            refused(
                &format!("{kept} {function} {of_trait}"),
                &[&format!("`{}`", ty.to_lowercase()), "no text"],
            );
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
