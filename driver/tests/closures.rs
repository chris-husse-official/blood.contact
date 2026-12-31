//! Parameters that take a closure of Blood's: what the view says about them, what the wrappers do with one, and which
//! ones no closure of Blood's can fill.

mod common;

use common::json::Json;
use common::*;

const TYPES: &str = "
    use std::cell::RefCell;
    #[blood::visible] pub struct Obj { v: Vec<u8> }
    #[blood::visible] pub struct Held<'a>(RefCell<Vec<&'a str>>);
    #[blood::visible] pub struct P { pub a: u8, pub b: u64 }
    pub trait Other {}
";

fn view(source: &str) -> Json {
    let dir = fresh_dir("closures");
    let out = compile(&dir, "good", &[], &format!("{TYPES}{source}"));
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

/// The first parameter of the only function.
fn closure(signature: &str) -> String {
    let view = view(&format!("#[blood::visible] {signature} {{ loop {{}} }}"));
    let function = view["functions"].find("name", "f");
    format!("{:?}", function["params"].list()[0]["type"])
}

fn refused(signature: &str, want: &[&str]) {
    let source = format!("{TYPES} #[blood::visible] {signature} {{ loop {{}} }}");
    let out = compile(&fresh_dir("closures"), "bad", &[], &source);
    assert_eq!(out.status.code(), Some(1), "accepted:\n{signature}\n{}", stderr(&out));
    for part in want.iter().chain(&["`f` cannot be exposed"]) {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{signature}\nin\n{}", stderr(&out));
    }
}

#[test]
fn every_way_to_take_a_closure() {
    let same = closure("pub fn f(g: impl Fn(u8) -> bool)");
    for signature in [
        "pub fn f<F: Fn(u8) -> bool>(g: F)",
        "pub fn f<F>(g: &F) where F: Fn(u8) -> bool + ?Sized",
        "pub fn f(g: &dyn Fn(u8) -> bool)",
        "pub fn f(g: &mut dyn Fn(u8) -> bool)",
        "pub fn f<F>(g: F) where F: Fn(u8) -> bool + Copy + Unpin",
        "pub fn f<'a, F>(g: F, text: &'a str) -> &'a str where F: Fn(u8) -> bool",
    ] {
        assert_eq!(closure(signature), same, "{signature}");
    }
    for (way, call) in [("FnMut", "fn_mut"), ("FnOnce", "fn_once")] {
        let shown = closure(&format!("pub fn f(g: impl {way}(u8) -> bool)"));
        assert_eq!(shown, same.replace("\"fn\"", &format!("{call:?}")), "{way}");
    }
}

/// Methods of a type under a `pub type` have parameters of the `impl` and of their own.
#[test]
fn closures_of_methods() {
    let view = view(
        "pub struct Of<'a, T>(&'a [T]);
         #[blood::expose] pub type OfByte<'a> = Of<'a, u8>;
         impl<'a, T> Of<'a, T> {
             pub fn each(&self, mut f: impl FnMut(&T)) { self.0.iter().for_each(|x| f(x)) }
             pub fn map<R>(&self, f: impl FnMut(&T) -> R) -> Vec<R> { self.0.iter().map(f).collect() }
         }",
    );
    let each = view["functions"].find("name", "each");
    assert_eq!(each["params"].list()[1]["type"]["kind"].str(), "closure");
    assert!(
        view["skipped"].find("item", "OfByte::map")["reason"]
            .str()
            .contains("is a type that the caller chooses")
    );
}

#[test]
fn closures_that_live_too_long() {
    refused("pub fn f(g: &'static dyn Fn())", &["`g`", "'static"]);
    refused("pub fn f<'a>(g: &'a dyn Fn(), x: &Held<'a>)", &["`'a`", "closure `g`", "leave it out"]);
    refused("pub fn f<'a>(g: &'a dyn Fn()) -> &'a str", &["`'a`", "closure `g`"]);
    refused("pub fn f<'a>(g: &'a mut dyn FnMut(&'a str), x: &str)", &["`g`", "lifetime with a name"]);
    refused("pub fn f<G: Fn()>(g: G) -> Option<G>", &["the result `G`"]);
    refused("pub fn f<G: Fn()>(g: G, all: &mut Vec<G>)", &["`all`"]);
    refused("pub fn f(g: std::cell::Cell<Box<dyn Fn()>>)", &["`g`"]);
}

/// What Rust may keep is a value of Blood's, of which the bounds say what it has to be.
#[test]
fn closures_that_rust_keeps() {
    for (signature, send, sync) in [
        ("pub fn f(g: impl Fn() + 'static)", false, false),
        ("pub fn f<'a>(g: impl Fn() + 'a, x: &'a str)", false, false),
        ("pub fn f<'a>(g: Box<dyn Fn(u8) -> String + 'a>, x: &'a str)", false, false),
        ("pub fn f(g: Box<dyn FnMut(&str)>)", false, false),
        ("pub fn f(g: std::rc::Rc<dyn Fn()>)", false, false),
        ("pub fn f(g: impl FnOnce() + Send + 'static)", true, false),
        ("pub fn f(g: Box<dyn FnOnce(Obj) -> Obj + Send>)", true, false),
        ("pub fn f(g: impl Fn() + Send)", true, false),
        ("pub fn f(g: &(dyn Fn() + Sync))", false, true),
        (
            "pub fn f<G>(g: G) where G: Fn() + Sync + Send + 'static + std::panic::UnwindSafe + std::panic::RefUnwindSafe",
            true,
            true,
        ),
        ("pub fn f(g: std::sync::Arc<dyn Fn(u8) -> Result<u8, String> + Send + Sync>)", true, true),
        // All copies have one state.
        ("pub fn f(g: impl Fn() + Clone + 'static)", false, false),
        ("pub fn f(g: impl Fn() + Clone + Send + 'static)", true, true),
    ] {
        let kept = closure(signature).contains("\"kept\"");
        assert!(kept, "{signature}");
        let view = view(&format!("#[blood::visible] {signature} {{ loop {{}} }}"));
        let kept = &view["functions"].find("name", "f")["params"].list()[0]["type"]["kept"];
        assert_eq!(*kept, Json::parse(&format!(r#"{{"send": {send}, "sync": {sync}}}"#)), "{signature}");
    }
    let copy = "a closure that Rust may keep and copy";
    refused("pub fn f(g: impl Fn() + Copy + 'static)", &[copy]);
    refused("pub fn f(g: impl FnMut() + Clone + Send)", &[copy]);
}

#[test]
fn closures_that_are_more_than_that() {
    refused("pub fn f<G: Fn() + Other>(g: G)", &["`G`", "Other"]);
    refused("pub fn f<R, G: Fn() -> R>(g: G)", &["`R`", "the caller chooses"]);
    refused("pub fn f(g: fn(u8))", &["`g`", "function pointer", "`impl Fn(..)`"]);
    refused("pub async fn f(g: impl Fn())", &["async", "`Send + 'static`"]);
}

#[test]
fn what_closures_cannot_get_or_give() {
    refused("pub fn f(g: impl Fn(&mut String))", &["`&mut String`"]);
    refused("pub fn f(g: impl Fn((u8, Obj)))", &["`(u8, Obj)`", "one by one"]);
    refused("pub fn f(g: impl Fn(&mut [u8]))", &["`&mut [u8]`"]);
    refused("pub fn f(g: impl Fn(&dyn Fn()))", &["`g`"]);
    refused("pub fn f(g: impl Fn(i128))", &["the closure `g` has `i128` in its type"]);
    refused("pub fn f(g: impl Fn(&str) -> &str)", &["`&str`", "a borrow that the closure gives"]);
    refused("pub fn f(g: impl Fn() -> &'static str)", &["a borrow that the closure gives"]);
    refused("pub fn f(g: impl Fn(&str) -> Held<'_>)", &["`Held<", "a borrow that the closure gives"]);
    refused("pub fn f(g: impl Fn() -> Result<u8, std::fmt::Error>)", &["Error"]);
}

/// The helpers that closures share are there once, and none is there without a closure that needs it.
#[test]
fn helpers() {
    let source = "#[blood::visible] pub fn f(g: impl Fn(Obj) -> String, h: impl Fn(Option<Obj>) -> String) {}
                  #[blood::visible] pub fn g(h: impl Fn(&Obj, &str, P) -> Option<bool>) {}";
    let made = view(source);
    let helpers = made["helpers"].list();
    assert_eq!(helpers.len(), 2, "{helpers:?}");
    assert_eq!(helpers[0]["symbol"].str(), "__blood_good__0take0");
    assert_eq!(helpers[1]["symbol"].str(), "__blood_good__0put1");
    let without = view("#[blood::visible] pub fn g(h: impl Fn(&Obj, &str, P) -> Option<bool>) {}");
    assert!(!format!("{without:?}").contains("helpers"));
}

/// A closure is none of the types that Blood fills in, wherever it stands among them.
#[test]
fn next_to_types_of_blood() {
    let view = view(
        "#[blood::expose] pub type Queue<T> = std::collections::VecDeque<T>;
         #[blood::visible] pub fn f<F, T, G: FnMut(u8)>(g: F, x: T, h: G) -> T where F: Fn(u8) -> u64 { loop {} }
         #[blood::visible] pub fn all<T>(q: Queue<T>, g: impl Fn(u8) -> u64) -> Queue<T> { loop {} }",
    );
    let f = view["functions"].find("name", "f");
    let kinds: Vec<_> = f["params"].list().iter().map(|p| p["type"]["kind"].str()).collect();
    assert_eq!(kinds, ["closure", "element", "closure"]);
    assert_eq!(f["elements"].list().len(), 1);
    // A closure that gets one of them is left out for now, and says so.
    let skipped = view["skipped"].find("item", "Queue::retain");
    assert!(format!("{skipped:?}").contains("Blood has to know those of a closure"), "{skipped:?}");
}
