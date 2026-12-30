//! What cannot cross is a compile error that names the item, never a wrapper that is wrong.

mod common;

use common::*;
use std::process::Command;

/// Compiles `source` as a consumer crate and expects an error containing every part of `want`.
fn refused(source: &str, want: &[&str]) {
    refused_with(&[], source, want);
}

fn refused_with(options: &[&str], source: &str, want: &[&str]) {
    let dir = fresh_dir("refused");
    let file = dir.join("bad.rs");
    std::fs::write(&file, source).unwrap();
    let out = Command::new(BLOOD_RUSTC)
        .args([
            "rustc",
            "--edition=2024",
            "--crate-type=staticlib",
            "--crate-name=bad",
            "--cfg",
            "blood_driver=\"test\"",
            "--out-dir",
        ])
        .arg(&dir)
        .args(options)
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
    let files = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(files, 1, "a refused crate leaves no library or view");
}

/// The same for one free function, with an opaque type `Obj` and a plain one `P` at hand.
fn refused_fn(signature: &str, want: &[&str]) {
    let source = format!(
        "#[blood::visible] pub struct Obj {{ v: Vec<u8> }}
         #[blood::visible] pub struct P {{ pub a: u8, pub b: u64 }}
         pub struct Hidden;
         #[blood::visible] {signature} {{ loop {{}} }}"
    );
    refused(&source, &[&["`f`"], want].concat());
}

#[test]
fn types_that_cannot_cross() {
    refused_fn("pub fn f() -> Vec<String>", &["`Vec<String>`"]);
    refused(
        "#[blood::visible] pub struct S { v: u8 } impl S { pub fn list(&self) -> Vec<String> { vec![] } }",
        &["`S::list`", "`Vec<String>`", "skip"],
    );
    refused_fn("pub fn f() -> String", &["String"]);
    refused_fn("pub fn f(x: i128)", &["i128"]);
    refused_fn("pub fn f(x: Hidden)", &["Hidden", "blood::visible"]);
    refused_fn("pub fn f(x: Option<Obj>)", &["Option<Obj>"]);
    refused_fn("pub fn f(x: &Option<Obj>)", &["Option<Obj>"]);
    refused_fn("pub fn f(x: Option<&str>)", &["Option<&str>"]);
    refused_fn("pub fn f(x: Result<u8, u8>)", &["Result<u8, u8>"]);
    refused_fn("pub fn f(x: &mut P)", &["&mut P"]);
    refused_fn("pub fn f(x: &Obj) -> &Obj", &["&Obj"]);
    refused_fn("pub fn f(x: &mut [u8]) -> &mut [u8]", &["&mut [u8]"]);
    refused_fn("pub fn f() -> Result<u8, Obj>", &["Obj", "error"]);
    refused_fn("pub fn f(x: &str) -> Result<u8, &str>", &["&str", "error"]);
    refused_fn("pub fn f() -> impl Copy", &["impl Copy"]);
}

#[test]
fn functions_that_cannot_cross() {
    refused_fn("pub fn f<T>(x: T)", &["generic", "free function"]);
    refused_fn("pub fn f(x: impl Copy)", &["generic"]);
    refused_fn("pub unsafe fn f()", &["unsafe"]);
    refused_fn("pub async fn f()", &["`f`"]);
}

#[test]
fn lifetimes_that_cannot_cross() {
    refused_fn("pub fn f() -> &'static str", &["'static"]);
    refused_fn("pub fn f(x: &'static str)", &["'static"]);
    refused_fn("pub fn f<'a>(x: &'a str, y: &'a str) -> &'a str", &["more than one parameter"]);
    refused_fn("pub fn f<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str", &["bound"]);
    refused_fn("pub fn f<'a>(x: &'a str) where 'a: 'static", &["bound"]);
    // `x` is decoded into the wrapper's own stack frame: the result would dangle.
    refused(
        "#[blood::visible] pub struct P { pub a: u8 }
         impl P { pub fn all(&self) -> &[u8] { std::slice::from_ref(&self.a) } }",
        &["`P::all`", "borrows from `self`"],
    );
}

/// Blood lets go of `&mut` when the call returns. A later call through `&self` could then free what the
/// result points to: here `set` replaces the text that `get` has lent.
#[test]
fn results_borrowed_from_a_mutable_object() {
    refused(
        "use std::cell::RefCell;
         #[blood::visible] pub struct S { c: RefCell<String> }
         impl S {
             pub fn get(&mut self) -> &str { self.c.get_mut() }
             pub fn set(&self, s: &str) { *self.c.borrow_mut() = s.to_string(); }
         }",
        &["`S::get`", "`self`", "`&self` method", "free function"],
    );
    refused_fn("pub fn f(x: &mut Obj) -> Option<&[u8]>", &["`x`", "&mut"]);
}

/// Blood reads these arrays in place, in declaration order.
#[test]
fn slices_need_the_c_layout() {
    refused(
        "#[blood::visible] pub struct R { pub a: u8, pub b: u64, pub c: u8 }
         #[blood::visible] pub fn f(x: &[R]) {}",
        &["`f`", "#[repr(C)]"],
    );
    refused_fn("pub fn f(x: &[Option<u8>])", &["Option<u8>"]);
    refused_fn("pub fn f(x: &[Obj])", &["Obj"]);
    refused_fn("pub fn f(x: &[&str])", &["&str"]);
}

#[test]
fn marks_that_mean_nothing() {
    refused("#[blood::visble] pub struct S;", &["blood::visble"]);
    refused("#[blood::visible(all)] pub struct S;", &["blood::visible"]);
    refused("#[blood::visible] pub trait T {}", &["blood::visible"]);
    refused("#[blood::visible] pub union U { pub a: u8 }", &["blood::visible"]);
    refused("pub struct S; impl S { #[blood::visible] pub fn f() {} }", &["blood::visible"]);
    refused("#[blood::skip] pub struct S;", &["blood::skip"]);
    refused("#[blood::skip] pub fn f() {}", &["blood::skip"]);
    refused("pub struct S; impl S { #[blood::skip] pub fn f() {} }", &["blood::skip"]);
    refused("#[blood::visible] pub struct S; impl S { #[blood::skip] fn f() {} }", &["blood::skip"]);
    refused(
        "#[blood::visible] pub struct S; impl Clone for S { #[blood::skip] fn clone(&self) -> S { S } }",
        &["blood::skip"],
    );
}

#[test]
fn types_that_cannot_be_visible() {
    refused("#[blood::visible] pub struct S<T> { pub t: T }", &["`S`", "generic"]);
    refused("#[blood::visible] pub struct S<'a> { pub t: &'a str }", &["`S`", "lifetime"]);
    refused("#[blood::visible] #[derive(Clone, Copy)] pub struct S { a: u8 }", &["`S`", "Copy"]);
    refused("#[blood::visible] #[repr(align(16))] pub struct S { a: u8 }", &["`S`", "16"]);
    refused("#[blood::visible] pub struct S { a: [u8] }", &["`S`", "size"]);
    refused("mod m { mod n { #[blood::visible] pub struct S { a: u8 } } }", &["`S`", "crate root"]);
}

#[test]
fn names_that_clash() {
    refused(
        "#[blood::visible] pub struct S { v: Vec<u8> } impl S { pub fn drop(&self) {} }",
        &["__blood_bad__S__drop"],
    );
    refused(
        "pub mod a { #[blood::visible] pub struct S { pub x: u8 } }
         pub mod b { #[blood::visible] pub struct S { pub x: u8 } }",
        &["`S`", "a::S"],
    );
}

/// Flags such as `RUSTFLAGS=-Cpanic=abort` win over the profile that `cargo blood build` sets.
#[test]
fn panics_have_to_unwind() {
    refused_with(&["-Cpanic=abort"], "#[blood::visible] pub fn f() {}", &["panic", "unwind", "RUSTFLAGS"]);
}
