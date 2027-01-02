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
    #[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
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
             pub fn map<R>(&self, f: impl FnMut(&T) -> R) -> Option<R> { self.0.iter().map(f).next() }
         }",
    );
    let each = view["functions"].find("name", "each");
    assert_eq!(each["params"].list()[1]["type"]["kind"].str(), "closure");
    let map = view["functions"].find("name", "map");
    assert_eq!(map["elements"].list()[0]["name"].str(), "R");
}

#[test]
fn closures_that_live_too_long() {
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
        ("pub fn f(g: impl Fn() + Copy + 'static)", false, false),
        ("pub fn f(g: impl FnOnce() + Clone + Send)", true, true),
        // These take turns.
        ("pub fn f(g: impl FnMut() + Clone + Send)", true, false),
        // Rust has it for ever, so nobody ends its state.
        ("pub fn f(g: &'static dyn Fn())", false, false),
        ("pub fn f(g: &'static mut (dyn FnMut() + Send))", true, false),
    ] {
        let kept = closure(signature).contains("\"kept\"");
        assert!(kept, "{signature}");
        let view = view(&format!("#[blood::visible] {signature} {{ loop {{}} }}"));
        let kept = &view["functions"].find("name", "f")["params"].list()[0]["type"]["kept"];
        assert_eq!(*kept, Json::parse(&format!(r#"{{"send": {send}, "sync": {sync}}}"#)), "{signature}");
    }
}

/// A pointer has no state, and does for a closure that has to be `Debug` or `Eq`.
#[test]
fn function_pointers() {
    for (signature, call) in [
        ("pub fn f(g: fn(u8) -> String)", "fn"),
        ("pub fn f(g: extern \"C\" fn(u8) -> String)", "fn"),
        ("pub fn f(g: unsafe fn(u8) -> String)", "fn"),
        ("pub fn f(g: impl FnMut(u8) -> String + std::fmt::Debug)", "fn"),
        ("pub fn f<F: Fn(u8) -> String + Eq + std::hash::Hash>(g: F, h: F)", "fn"),
    ] {
        let view = view(&format!("#[blood::visible] {signature} {{ loop {{}} }}"));
        let made = &view["functions"].find("name", "f")["params"].list()[0]["type"];
        assert_eq!(made["call"].str(), call, "{signature}");
        assert_eq!(made["kept"], Json::parse(r#"{"send": true, "sync": true, "pointer": true}"#), "{signature}");
    }
    refused("pub fn f<T>(x: T, g: fn(T) -> T) -> T", &["`T`", "a function pointer gives", "take `impl Fn(..)`"]);
    refused("pub fn f(g: extern \"system\" fn(u8))", &["calling convention"]);
    refused("pub fn f(g: fn(&str) -> &str)", &["a borrow that the closure gives"]);
}

/// The view says that there need not be one.
#[test]
fn closures_in_an_option() {
    let same = closure("pub fn f(g: impl Fn(u8) -> bool)");
    for signature in [
        "pub fn f(g: Option<impl Fn(u8) -> bool>)",
        "pub fn f(g: Option<&dyn Fn(u8) -> bool>)",
        "pub fn f<'a>(g: Option<&'a mut dyn Fn(u8) -> bool>)",
    ] {
        let view = view(&format!("#[blood::visible] {signature} {{ loop {{}} }}"));
        let made = &view["functions"].find("name", "f")["params"].list()[0]["type"];
        assert_eq!(made["optional"], Json::parse("true"), "{signature}");
        assert_eq!(made["params"], Json::parse(r#"[{"type": {"kind": "u8"}}]"#), "{signature}");
    }
    assert!(!same.contains("optional"));
    refused("pub fn f(g: Option<Option<impl Fn()>>)", &["`g`"]);
}

#[test]
fn closures_that_are_more_than_that() {
    refused("pub fn f<G: Fn() + Other>(g: G)", &["`G`", "Other"]);
    // Whether Rust may copy one has to stand in its own bounds: the wrapper looks at these.
    refused("pub fn f<G: FnMut()>(g: G) where Option<G>: Clone", &["generic"]);
}

#[test]
fn what_closures_cannot_get_or_give() {
    for signature in [
        "pub fn f(g: impl Fn(&mut String))",
        "pub fn f(g: impl Fn((u8, Obj)))",
        "pub fn f(g: impl Fn(&mut [u8]))",
        "pub fn f(g: impl Fn() -> Bits)",
        "pub fn f(g: impl Fn(&str) -> std::borrow::Cow<'_, str>)",
        "pub fn f<'a>(x: &'a str, g: impl Fn(&'a str))",
    ] {
        closure(signature);
    }
    // Blood cannot change what is inside of a borrowed `Option`.
    refused("pub fn f(g: impl Fn(Option<&mut [u8]>))", &["`&mut` slice in it", "gets alone"]);
    refused("pub fn f(g: impl Fn((&str, Obj)))", &["`(&str, Obj)`", "one by one"]);
    refused("pub fn f(g: impl Fn((u8, Held<'_>)))", &["an object that borrows", "one by one"]);
    // Behind a `&`, a `&mut` is one to read through.
    refused("pub fn f<T>(g: impl Fn(&(&T, &mut T)))", &["`g`", "a `&mut` that stays in Rust"]);
    refused("pub fn f(g: impl Fn(&(u8, &mut Obj)))", &["`g`", "a `&mut` that stays in Rust"]);
    refused("pub fn f(g: impl Fn(&dyn Fn()))", &["`g`", "pub type Name<'a> = Box<dyn Fn() + 'a>;"]);
    refused("pub fn f(g: impl Fn(*const str))", &["the closure `g` has `*const str` in its type"]);
    refused("pub fn f(g: impl Fn() -> Result<u8, std::fmt::Error>)", &["Error"]);
    // Rust builds on it that such a closure does not return, and nothing keeps one of Blood's from it.
    refused("pub fn f(g: fn(u8) -> !)", &["`g`", "`!`"]);
}

/// What a closure lends Rust may be a part of what it gets, or a constant.
#[test]
fn closures_that_give_a_borrow() {
    for (signature, lends) in [
        ("pub fn f(g: impl Fn(&str) -> &str)", "arguments"),
        ("pub fn f(g: impl Fn(&Obj, u8) -> Option<&str>)", "arguments"),
        ("pub fn f(g: impl Fn(&str) -> Held<'_>)", "arguments"),
        ("pub fn f(g: Box<dyn FnOnce(&str) -> &str>)", "arguments"),
        ("pub fn f(g: impl Fn() -> &'static str)", "static"),
    ] {
        assert!(closure(signature).contains(&format!("{lends:?}")), "{signature}: {}", closure(signature));
    }
    refused("pub fn f<'a>(x: &'a str, g: impl Fn(&str) -> &'a str)", &["a lifetime with a name"]);
    refused("pub fn f(g: impl Fn(&mut Obj) -> &str)", &["something that it may change"]);
    refused("pub fn f(g: impl for<'a> Fn(&'a str, &str) -> &'a str)", &["one of several things"]);
    refused("pub fn f(g: Box<dyn Fn(&str) -> &str>)", &["Rust may keep the closure"]);
    refused("pub fn f(g: Box<dyn FnOnce() -> &'static str>)", &["Rust may keep the closure"]);
    refused("pub fn f(g: impl Fn(&P) -> &P)", &["Blood has only a copy"]);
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
    // A closure can get one of them, and give one.
    for name in ["retain", "retain_mut", "resize_with", "pop_front_if"] {
        assert_eq!(view["functions"].find("name", name)["owner"].str(), "Queue");
    }
}

/// Values of Blood's own types: a borrow is an address, a value moves as its words, and what a closure gives goes into
/// `room`.
#[test]
fn values_of_a_type_parameter() {
    let element = |name: &str| format!(r#"{{"kind": "element", "name": "{name}"}}"#);
    let same = |signature: &str, params: &[String], result: &str, error: &str| {
        let view = view(&format!("#[blood::visible] {signature} {{ loop {{}} }}"));
        let closure = &view["functions"].find("name", "f")["params"].list()[0]["type"];
        let params: Vec<_> = params.iter().map(|p| format!(r#"{{"type": {p}}}"#)).collect();
        assert_eq!(closure["params"], Json::parse(&format!("[{}]", params.join(", "))), "{signature}");
        assert_eq!(closure["result"], Json::parse(result), "{signature}");
        assert_eq!(closure["error"], Json::parse(error), "{signature}");
    };
    let (t, u) = (element("T"), element("U"));
    let borrow = |of: &str, mutable: bool| format!(r#"{{"kind": "ref", "mut": {mutable}, "to": {of}}}"#);
    let room = |of: &str| format!(r#"{{"type": {of}, "room": true}}"#);
    let bool = r#"{"type": {"kind": "bool"}}"#;
    same("pub fn f<T>(g: impl Fn(&T) -> bool)", &[borrow(&t, false)], bool, "null");
    same("pub fn f<T>(g: &mut dyn FnMut(&mut T) -> bool)", &[borrow(&t, true)], bool, "null");
    same("pub fn f<T, U>(g: impl FnMut(T) -> U)", &[t.clone()], &room(&u), "null");
    let option = |of: &str| format!(r#"{{"kind": "option", "of": {of}}}"#);
    same("pub fn f<T, U>(g: impl FnMut(Option<T>) -> Option<U>)", &[option(&t)], &room(&option(&u)), "null");
    // Each part of a `Result` comes in the way that fits it.
    same(
        "pub fn f<T, U>(g: impl Fn(&T) -> Result<U, u8>)",
        &[borrow(&t, false)],
        &room(&u),
        r#"{"type": {"kind": "u8"}}"#,
    );
    let view = view("#[blood::visible] pub fn f<T>(g: impl Fn() -> Result<T, String>) { loop {} }");
    let error = &view["functions"].find("name", "f")["params"].list()[0]["type"]["error"];
    assert_eq!(error["type"]["kind"].str(), "string");
    let put = view["helpers"].find("symbol", error["put"].str());
    assert_eq!(put["params"].list().len(), 2);
}

#[test]
fn values_of_a_type_parameter_that_a_closure_keeps() {
    let view = view(
        "#[blood::expose] pub type Task<T> = std::thread::JoinHandle<T>;
         #[blood::visible] pub fn go<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Task<T> {
             std::thread::spawn(f)
         }",
    );
    let go = view["functions"].find("name", "go");
    assert_eq!(go["params"].list()[0]["type"]["result"]["room"], Json::parse("true"));
}

/// What a container asks of its values counts for a closure that gets one, too.
#[test]
fn closures_and_containers() {
    let queue = "#[blood::expose] pub type Queue<T> = std::collections::VecDeque<T>;";
    let good = view(&format!(
        "{queue} #[blood::visible] pub fn f<T>(q: &Queue<T>, g: impl Fn(&Queue<T>, &T) -> bool) {{}}"
    ));
    let given = &good["functions"].find("name", "f")["params"].list()[1]["type"]["params"].list()[0]["type"];
    assert_eq!(given["to"]["of"], Json::parse(r#"["T"]"#));
    refused(
        &format!(
            "pub fn other() {{}} {queue} #[blood::visible] pub fn f<T: Ord>(g: impl Fn(&Queue<T>) -> T)"
        ),
        &["it needs `T: Ord`", "`Queue`"],
    );
}

#[test]
fn values_of_a_type_parameter_that_cannot_cross() {
    refused("pub fn f<T>(g: impl Fn() -> (std::collections::HashMap<u8, String>, T))", &["`(HashMap<u8, String>, T)`"]);
    refused(
        "pub fn f<T>(g: impl Fn() -> Vec<(T, std::collections::HashMap<u8, String>)>)",
        &["`Vec<(T, HashMap<u8, String>)>`", "is a value of Blood"],
    );
    refused("pub fn f<T>(g: impl Fn(&T) -> &T)", &["a borrow that the closure gives"]);
    refused("pub fn f<T>(g: impl Fn(&mut Option<T>))", &["`&mut Option<T>`"]);
}

/// A future is what the closure gives, or a closure itself, and Blood sees nothing of it.
#[test]
fn closures_and_futures() {
    let block_on = "#[blood::block_on] pub fn block_on<F: std::future::Future>(f: F) -> F::Output { loop {} } use std::{future::Future, pin::Pin};";
    let text = closure("pub fn f(g: impl Fn(u8) -> Option<String>)");
    for signature in [
        "pub fn f<F: Future<Output = Option<String>>>(g: impl Fn(u8) -> F)",
        "pub fn f(g: impl AsyncFn(u8) -> Option<String>)",
        "pub fn f(g: impl Fn(u8) -> Pin<Box<dyn Future<Output = Option<String>>>>)",
        "pub fn f(g: impl Fn(u8) -> Pin<Box<dyn Future<Output = Option<String>> + Send>>)",
    ] {
        let view = view(&format!("{block_on} #[blood::visible] {signature} {{}}"));
        let made = &view["functions"].find("name", "f")["params"].list()[0]["type"];
        assert_eq!(format!("{made:?}"), text, "{signature}");
    }
    let view = view(&format!("{block_on} #[blood::visible] pub async fn f(g: impl Future<Output = u8>) {{}}"));
    let taken = &view["functions"].find("name", "f")["params"].list()[0]["type"];
    assert_eq!(taken["kind"].str(), "closure");
    assert!(taken["params"].list().is_empty());
    // What it gives is for the caller to say.
    let view = crate::view(&format!("{block_on} #[blood::visible] pub fn f(g: impl Future) {{}}"));
    let taken = &view["functions"].find("name", "f")["params"].list()[0]["type"];
    assert_eq!((taken["kind"].str(), taken["result"]["type"]["kind"].str()), ("closure", "element"), "{taken:?}");
    // Nobody could say what it gives.
    refused("pub fn f<F: std::future::Future>(g: impl Fn() -> F)", &["Future`"]);
}

/// Short names of types stand in the reasons of the view, also if rustc itself has nothing to report.
#[test]
fn reasons_without_a_report() {
    let source = "#[blood::expose(methods = [new, len])] pub type List<T> = Vec<T>;";
    let out = compile(&fresh_dir("closures"), "good", &[], source);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stderr(&out), "");
}

/// One closure of Rust's makes both, so they have one type.
#[test]
fn one_type_parameter_for_several_closures() {
    for parameters in ["a: F, b: F", "a: &F, b: F"] {
        let one = closure("pub fn f(a: impl Fn(u64) -> u64) -> u64");
        assert_eq!(closure(&format!("pub fn f<F: Fn(u64) -> u64>({parameters}) -> u64")), one);
    }
    refused("pub fn f<F: Fn(u64) -> u64>(x: u64) -> u64", &["`F` is a closure that no parameter takes"]);
}

/// The way out is in the message.
#[test]
fn a_result_that_keeps_a_closure() {
    // Blood gives one that borrows nothing, so the lifetime can be any.
    let kept = closure("pub fn f<'a>(g: impl Fn(u8) -> bool + 'a) -> Held<'a>");
    assert_eq!(kept, closure("pub fn f(g: impl Fn(u8) -> bool + 'static)"));
    assert_eq!(closure("pub fn f<F: Fn(u8) -> bool>(g: F) -> F::Output"), closure("pub fn f(g: impl Fn(u8) -> bool)"));
    // Here it says more than how long the closure is there.
    let refused_for = |signature: &str, why: &str| refused(signature, &[why]);
    refused_for("pub fn f<'a>(g: impl Fn(&'a str) -> bool + 'a) -> Held<'a>", "borrows from none of its parameters");
    refused_for("pub fn f<'a>(g: impl Fn(u8) -> &'a str + 'a) -> Held<'a>", "lifetime with a name");
    refused_for(
        "pub fn f<'a, 'b: 'a>(g: impl Fn(u8) -> bool + 'a, h: impl Fn(&'b str) + 'b) -> Held<'a>",
        "borrows from none of its parameters",
    );
}

/// Only the marker of the trait has the parameters, and the mark says which.
#[test]
fn what_a_mark_says_that_a_closure_gets() {
    let traits = "
        pub trait Run<M> { fn run(self); }
        impl<F: FnMut()> Run<fn()> for F { fn run(mut self) { self() } }
        impl<F: FnMut(u32)> Run<fn(u32)> for F { fn run(mut self) { self(1) } }
        impl<F: FnMut(&str) -> u8> Run<fn(&str) -> u8> for F { fn run(mut self) { self(\"a\"); } }
        pub trait Need { type Item<'w>; }
        #[blood::visible] pub struct Part<'w>(&'w str);
        impl Need for Part<'_> { type Item<'w> = Part<'w>; }
        pub struct Called;
        impl<F, A: Need> Run<(Called, fn(A))> for F where for<'a> &'a mut F: FnMut(A) + FnMut(A::Item<'_>) { fn run(self) {} }";
    let view = view(&format!(
        "{traits}
         #[blood::visible(with = [run(M = fn()), run(M = fn(u32)), run(M = fn(&str) -> u8), run(M = (Called, fn(Part)))])] pub fn run<M>(f: impl Run<M>) {{ f.run() }}"
    ));
    let closure = |name: &str| {
        let f = view["functions"].list().iter().find(|f| f["name"].str() == name).unwrap_or_else(|| panic!("no {name}"));
        let closure = &f["params"].list()[0]["type"];
        assert_eq!((closure["kind"].str(), closure["call"].str()), ("closure", "fn_mut"), "{name}");
        closure["params"].list().iter().map(|p| p["type"]["kind"].str().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(closure("run_unit"), [""; 0]);
    assert_eq!(closure("run_u32"), ["u32"]);
    assert_eq!(closure("run_str_u8"), ["str"]);
    assert_eq!(closure("run_part"), ["named"]);
    for (marker, want) in [
        ("fn(u64)", "`M` cannot be `fn(u64)`: the bounds of `run` do not hold then"),
        ("fn(u32, u32) -> bool", "`M` cannot be `fn(u32, u32) -> bool`"),
        ("fn(_)", "takes no arguments, except"),
        ("fn(u32) -> FnMut", "takes no arguments, except"),
    ] {
        let source = format!("{traits} #[blood::visible(with = [run(M = {marker})])] pub fn run<M>(f: impl Run<M>) {{ f.run() }}");
        let out = compile(&fresh_dir("closures"), "bad", &[], &source);
        assert!(stderr(&out).contains(want), "no `{want}` in\n{}", stderr(&out));
    }
}
