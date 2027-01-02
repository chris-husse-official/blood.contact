//! Closures and iterators that Rust gives: values of a type `Box<dyn Trait>` that has a name, and `impl Trait` in one.

mod common;

use common::json::Json;
use common::*;

const TYPES: &str = "
    #[blood::expose] pub type Step = Box<dyn Fn(u64) -> u64 + Send + Sync>;
    #[blood::expose] pub type LocalStep = Box<dyn Fn(u64) -> u64>;
    #[blood::expose] pub type Count = Box<dyn FnMut() -> u64 + Send>;
    #[blood::expose] pub type Finish = Box<dyn FnOnce(String) -> Result<String, std::num::ParseIntError> + Send>;
    #[blood::expose] pub type Test<'a> = Box<dyn Fn(&str) -> bool + 'a>;
    #[blood::expose] pub type Words<'a> = Box<dyn Iterator<Item = &'a str> + 'a>;
";

fn view(source: &str) -> Json {
    let dir = fresh_dir("returned");
    let out = compile(&dir, "good", &[], &format!("{TYPES}{source}"));
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

fn refused(source: &str, want: &[&str]) {
    let out = compile(&fresh_dir("returned"), "bad", &[], &format!("{TYPES}{source}"));
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

fn method<'a>(view: &'a Json, owner: &str) -> &'a Json {
    let all = view["functions"].list();
    let is_it = |f: &&Json| f["owner"] == Json::parse(&format!("{owner:?}")) && f["name"].str() == "call";
    all.iter().find(is_it).unwrap_or_else(|| panic!("no `{owner}::call` in {all:?}"))
}

/// The type of the result of the function `f`.
fn gives(source: &str) -> String {
    let view = view(&format!("#[blood::visible] {source}"));
    let result = &view["functions"].find("name", "f")["result"];
    match result["kind"].str() {
        "option" => result["of"]["name"].str().to_string(),
        _ => result["name"].str().to_string(),
    }
}

#[test]
fn a_closure_with_a_name_can_be_called() {
    let view = view("");
    let kinds = |owner: &str| {
        let params = method(&view, owner)["params"].list();
        params.iter().map(|p| format!("{} {}", p["name"].str(), p["type"]["kind"].str())).collect::<Vec<_>>()
    };
    assert_eq!(kinds("Step"), ["self ref", "arg0 u64"]);
    assert_eq!(kinds("Count"), ["self ref"]);
    // It is gone after the call.
    assert_eq!(kinds("Finish"), ["self named", "arg0 string"]);
    assert_eq!(method(&view, "Finish")["error"]["name"].str(), "ParseIntError");
    assert_eq!(method(&view, "Test")["borrows"], Json::parse("null"));
}

#[test]
fn a_closure_without_a_name_goes_into_a_box_that_has_one() {
    // The one that can do most.
    assert_eq!(gives("pub fn f(n: u64) -> impl Fn(u64) -> u64 { move |x| x + n }"), "Step");
    assert_eq!(
        gives("pub fn f(n: u64) -> impl Fn(u64) -> u64 { let n = std::rc::Rc::new(n); move |x| x + *n }"),
        "LocalStep"
    );
    assert_eq!(gives("pub fn f(mut n: u64) -> impl FnMut() -> u64 { move || { n += 1; n } }"), "Count");
    assert_eq!(gives("pub fn f(n: u64) -> Option<impl Fn(u64) -> u64> { Some(move |x| x + n) }"), "Step");
    assert_eq!(
        gives("pub fn f(n: u64) -> Result<impl Fn(u64) -> u64, String> { Ok(move |x| x + n) }"),
        "Step"
    );
    assert_eq!(gives("pub fn f(text: &str) -> impl Iterator<Item = &str> { text.split(' ') }"), "Words");
}

#[test]
fn what_a_closure_borrows() {
    let view = view(
        "#[blood::visible] pub fn longer(than: &str) -> impl Fn(&str) -> bool { move |t| t.len() > than.len() }
         #[blood::visible] pub fn boxed<'a>(than: &'a str) -> Test<'a> { Box::new(longer(than)) }
         #[blood::visible] pub fn empty() -> impl Fn(&str) -> bool { |t| t.is_empty() }",
    );
    let borrows = |name| view["functions"].find("name", name)["borrows"].clone();
    assert_eq!(borrows("longer"), Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(borrows("boxed"), Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(borrows("empty"), Json::parse("[[]]"));
}

/// What a closure gives can come from what it gets, or from what it holds.
#[test]
fn what_a_call_borrows() {
    let view = view(
        "#[blood::expose] pub type Cut = Box<dyn Fn(&str) -> &str>;
         #[blood::expose] pub type Find<'a> = Box<dyn Fn(u64) -> &'a str + 'a>;",
    );
    assert_eq!(method(&view, "Cut")["borrows"], Json::parse(r#"[[{"param": 1}]]"#));
    assert_eq!(method(&view, "Find")["borrows"], Json::parse(r#"[[{"param": 0, "lifetime": 0}]]"#));
}

/// A closure can store what it gets, so nothing that only the call borrows may have the lifetime of the box.
#[test]
fn what_a_call_puts_into_a_closure() {
    refused(
        "#[blood::expose] pub type Sink<'a> = Box<dyn FnMut(&'a str) + 'a>;",
        &["`Sink::call`", "cannot be exposed"],
    );
}

/// The driver makes one, inside of the service or of the type with the method.
#[test]
fn closures_and_iterators_without_a_name() {
    assert_eq!(gives("pub fn f() -> impl Fn(u8) -> u8 { |x| x }"), "Rust.GivenF");
    assert_eq!(gives("pub fn f() -> fn(u8) -> u8 { |x| x }"), "Rust.GivenF");
    assert_eq!(gives("pub fn f() -> Option<impl Fn(u8) -> u8> { Some(|x| x) }"), "Rust.GivenF");
    assert_eq!(gives("pub fn f() -> Result<impl FnMut(u8) -> u8, String> { Ok(|x| x) }"), "Rust.GivenF");
    assert_eq!(gives("pub fn f() -> impl std::fmt::Display { 5 }"), "Rust.GivenF");
    // `Step` may not borrow, so this is another type.
    let borrows = "pub fn f(n: &str) -> impl Fn(u64) -> u64 { move |x| x + n.len() as u64 }";
    assert_eq!(gives(borrows), "Rust.GivenF");
    let shared = view(
        "#[blood::visible] pub struct Seven(Vec<u8>);
         impl Seven {
             pub fn a_b(&self) -> impl Fn(u8) -> u8 { |x| x + self.0[0] }
             pub fn b(&self) -> impl Fn(u8) -> u8 { |x| x - self.0[0] }
         }
         #[blood::visible] pub fn c() -> impl Fn(u8) -> u8 { |x| x }",
    );
    let result = |name| shared["functions"].find("name", name)["result"]["name"].str().to_string();
    assert_eq!([result("a_b"), result("b"), result("c")], ["Seven.GivenAB"; 3]);
    let borrows = |name| shared["functions"].find("name", name)["borrows"].clone();
    assert_eq!(borrows("b"), Json::parse(r#"[[{"param": 0}]]"#));
    assert_eq!(borrows("c"), Json::parse("[[]]"));
}

/// The box has one lifetime, for the shortest of all that the value borrows for.
#[test]
fn what_borrows_for_more_than_one_lifetime() {
    let view = self::view(
        "#[blood::visible] pub fn two<'a, 'b>(a: &'a str, b: &'b str) -> impl Fn(&str) -> bool + use<'a, 'b> {
             move |t| t == a || t == b
         }",
    );
    let borrows = view["functions"].find("name", "two")["borrows"].clone();
    assert_eq!(borrows, Json::parse(r#"[[{"param": 0}, {"param": 1}]]"#));
    // Something shorter could get into the cell, and then out of it where it is longer.
    refused(
        "#[blood::visible] pub fn f<'a, 'b>(a: &'a std::cell::Cell<&'b str>, b: &'b str)
             -> impl Iterator<Item = &'a std::cell::Cell<&'b str>> { let _ = b; std::iter::once(a) }",
        &["`f`"],
    );
}

/// The box says nothing of what a closure holds, so that has to follow from the bounds.
#[test]
fn closures_that_hold_what_blood_gave() {
    let twice = "move |x| g(g(x))";
    assert_eq!(
        gives(&format!("pub fn f(g: impl Fn(u64) -> u64 + 'static) -> impl Fn(u64) -> u64 {{ {twice} }}")),
        "LocalStep"
    );
    let shared = "Fn(u64) -> u64 + Send + Sync + 'static";
    assert_eq!(gives(&format!("pub fn f(g: impl {shared}) -> impl Fn(u64) -> u64 {{ {twice} }}")), "Step");
    // What holds it is there after the call, so Blood gives one away.
    assert_eq!(gives(&format!("pub fn f(g: impl Fn(u64) -> u64) -> impl Fn(u64) -> u64 {{ {twice} }}")), "LocalStep");
    // A value of Blood borrows nothing and may go to any thread, so nobody has to see that it is in there.
    assert_eq!(gives("pub fn f<T: 'static>(t: T) -> impl Fn(u64) -> u64 { move |x| { let _ = &t; x } }"), "Step");
}

#[test]
fn closures_that_cannot_be_called() {
    let cut = "#[blood::visible] pub struct Obj(Vec<u8>); #[blood::expose] pub type Sort = Box<dyn Fn(&mut Vec<Obj>)>;";
    refused(cut, &["`Sort::call`", "cannot be exposed"]);
    refused(
        "#[blood::expose(methods = [run])] pub type Run = Box<dyn Fn()>;",
        &["`Run`", "only method", "`call`"],
    );
}
