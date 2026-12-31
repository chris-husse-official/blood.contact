//! What cannot cross is a compile error that names the item, never a wrapper that is wrong.

mod common;

use common::*;
use std::path::Path;

/// Compiles `source` as a consumer crate and expects an error containing every part of `want`.
fn refused(source: &str, want: &[&str]) {
    refused_with(&[], source, want);
}

fn refused_with(options: &[&str], source: &str, want: &[&str]) {
    let dir = fresh_dir("refused");
    let out = compile(&dir, "bad", options, source);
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
    refused_fn("pub fn f(x: i128)", &["i128"]);
    refused_fn("pub fn f(x: Hidden)", &["Hidden", "blood::visible"]);
    refused_fn("pub fn f(x: Option<Obj>)", &["Option<Obj>"]);
    refused_fn("pub fn f(x: &Option<Obj>)", &["Option<Obj>"]);
    refused_fn("pub fn f(x: Option<&str>)", &["Option<&str>"]);
    refused_fn("pub fn f(x: Result<u8, u8>)", &["Result<u8, u8>"]);
    refused_fn("pub fn f(x: &mut P)", &["&mut P"]);
    refused_fn("pub fn f(x: &mut str)", &["`&mut str`"]);
    refused_fn("pub fn f(x: &&str)", &["`&&str`"]);
    refused_fn("pub fn f(x: &Obj) -> &Obj", &["&Obj"]);
    refused_fn("pub fn f(x: &mut [u8]) -> &mut [u8]", &["&mut [u8]"]);
    refused_fn("pub fn f() -> Result<u8, Obj>", &["Obj", "error"]);
    refused_fn("pub fn f() -> impl Copy", &["impl Copy"]);
}

/// Blood owns its texts and lists, so Rust cannot take them over.
#[test]
fn owned_text_and_lists_as_parameters() {
    for ty in ["String", "&String", "&mut String", "Option<String>", "Vec<u8>", "&Vec<u8>"] {
        refused_fn(&format!("pub fn f(x: {ty})"), &["`x`", &format!("`{ty}`"), "`&str`", "`&[T]`"]);
    }
    let named = "#[blood::visible] pub struct Named { pub id: u8, pub text: Option<String> }";
    for ty in ["Named", "&Named", "Option<Named>"] {
        let source = format!("{named} #[blood::visible] pub fn f(x: {ty}) {{}}");
        refused(&source, &["`f`", "`x`", &format!("`{ty}`"), "`&str`", "`&[T]`"]);
    }
    let method = "impl Named { pub fn len(&self) -> u8 { 0 } }";
    let public = "all fields of `Named` are public";
    refused(&format!("{named} {method}"), &["`Named::len`", public, "plain struct", "private field", "skip"]);
    let public = "all fields of `Kind` are public";
    let kind = "#[blood::visible] pub enum Kind { A(String) } impl Kind { pub fn len(&self) -> u8 { 0 } }";
    refused(kind, &["`Kind::len`", public, "plain enum", "struct of your own with a private field", "skip"]);
    let slice = "#[blood::visible] pub fn f(x: &[Named]) {}";
    refused(&format!("{named} {slice}"), &["`f`", "`Named`", "cannot be the element of a slice"]);
}

#[test]
fn lists_of_other_things() {
    for element in ["P", "()", "&'static str", "Option<u8>", "Vec<u8>", "char", "i128"] {
        refused_fn(&format!("pub fn f() -> Vec<{element}>"), &[&format!("`Vec<{element}>`")]);
    }
}

/// The arguments of `G` grow with every step into it. rustc cannot drop such a value, so a wrapper for `Grows`
/// would not compile, but the analysis has to end and report `f`.
#[test]
fn generics_that_grow() {
    refused(
        "#[blood::visible] pub struct Grows { pub x: G<u8>, pub all: Vec<Grows> }
         pub struct G<T> { pub t: T, pub x: Option<Vec<G<(T, T)>>> }
         #[blood::visible] pub fn f(x: &[Grows], y: &G<u8>) {}",
        &["`f`", "`Grows`", "cannot be the element of a slice"],
    );
}

#[test]
fn errors_that_have_no_text() {
    let error = "pub struct Silent { code: u8 }";
    let f = "#[blood::visible] pub fn f() -> Result<u8, Silent> { loop {} }";
    refused(&format!("{error} {f}"), &["`f`", "`Silent`", "`Display`", "`Debug`"]);
    // Plain data is no text: it only lacks the mark.
    let plain = "#[derive(Debug)] pub struct Silent { pub code: u8, pub text: String }";
    refused(&format!("{plain} {f}"), &["`f`", "`Silent`", "#[blood::visible]"]);
    refused(
        "#[blood::visible] pub fn f() -> Result<u8, std::fmt::Error> { loop {} }",
        &["`f`", "Error`", "#[blood::expose] pub use"],
    );
}

/// The text gets a type in Blood, named like the error.
#[test]
fn names_of_errors_that_clash() {
    let f = |error: &str| format!("#[blood::visible] pub fn f() -> Result<u8, {error}> {{ loop {{}} }}");
    let object = "#[blood::visible] #[derive(Debug)] pub struct Opaque { code: u8, v: Vec<u8> }";
    refused(&format!("{object} {}", f("Opaque")), &["`f`", "`Opaque`", "object", "remove its mark"]);
    let taken = "#[blood::visible] pub struct Error { pub code: u8 }";
    refused(&format!("{taken} {}", f("std::io::Error")), &["`f`", "io::Error`", "`Error`", "String"]);
    let taken = "#[blood::visible] pub struct Message { pub code: u8 }";
    refused(&format!("{taken} {}", f("String")), &["`f`", "`Message`"]);
    let other = "pub mod m { #[derive(Debug)] pub struct Error { code: u8 } }
        #[blood::visible] pub fn g() -> Result<u8, m::Error> { loop {} }";
    refused(&format!("{} {other}", f("std::io::Error")), &["`g`", "m::Error`", "`Error`", "`f`"]);
}

#[test]
fn functions_that_cannot_cross() {
    refused_fn("pub fn f<T>(x: T)", &["generic", "free function"]);
    refused_fn("pub fn f(x: impl Copy)", &["generic"]);
    refused_fn("pub unsafe fn f()", &["unsafe"]);
    refused_fn("pub async fn f()", &["`f`"]);
}

/// A symbol has to be ASCII. The error is about the item, not about the wrappers.
#[test]
fn names_that_are_no_symbol() {
    refused("#[blood::visible] pub fn größe() {}", &["`größe`", "ASCII", "bad.rs:1"]);
    refused(
        "#[blood::visible] pub struct S { v: Vec<u8> } impl S { pub fn größe(&self) {} }",
        &["`S::größe`", "ASCII", "skip", "bad.rs:1"],
    );
    refused("#[blood::visible] pub struct Größe { v: Vec<u8> }", &["`Größe`", "ASCII", "bad.rs:1"]);
}

#[test]
fn lifetimes_that_cannot_cross() {
    refused_fn("pub fn f() -> &'static str", &["'static"]);
    refused_fn("pub fn f(x: &'static str)", &["'static"]);
    refused_fn("pub fn f<'a>(x: &'a str, y: &'a str) -> &'a str", &["more than one parameter"]);
    refused_fn("pub fn f<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str", &["bound"]);
    refused_fn("pub fn f<'a>(x: &'a str) where 'a: 'static", &["bound"]);
    refused_fn("pub fn f() -> &'static Obj", &["&'static Obj"]);
    // `x` is decoded into the wrapper's own stack frame: the result would dangle.
    refused(
        "#[blood::visible] pub struct P { pub a: u8 }
         impl P { pub fn all(&self) -> &[u8] { std::slice::from_ref(&self.a) } }",
        &["`P::all`", "borrows from `self`"],
    );
}

/// With one lifetime for both, a method could keep `y` inside `x`.
#[test]
fn lifetimes_that_link_two_parameters() {
    refused_fn("pub fn f<'a>(x: &'a mut Obj, y: &'a str)", &["`x`", "`y`", "`'a`", "lifetime of its own"]);
    refused(
        "#[blood::visible] pub struct S { v: Vec<u8> }
         impl S { pub fn keep<'a>(&'a self, n: u8, text: &'a [u8]) {} }",
        &["`S::keep`", "`self`", "`text`", "skip"],
    );
}

/// Blood holds the bytes of a `Copy` value inline and may pass the address of a copy.
#[test]
fn results_borrowed_from_a_copy_type() {
    refused(
        "#[blood::visible] #[derive(Clone, Copy)] pub struct S { v: [u8; 4] }
         impl S { pub fn bytes(&self) -> &[u8] { &self.v } }",
        &["`S::bytes`", "borrows from `self`", "`Copy`", "by value"],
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

/// The same for a function on types with a lifetime: `Cut` is `Copy`, `Reader` is not, and `Held` can take
/// something in through `&`.
fn refused_borrow(function: &str, want: &[&str]) {
    let source = format!(
        "use std::cell::Cell;
         #[blood::visible] pub struct Obj {{ v: Vec<u8> }}
         #[blood::visible] #[derive(Clone, Copy)] pub struct Cut<'a>(&'a str);
         #[blood::visible] pub struct Reader<'a> {{ rest: &'a str }}
         #[blood::visible] pub struct Held<'a>(Cell<&'a str>);
         #[blood::visible] pub {function}"
    );
    refused(&source, &[&["`f`"], want].concat());
}

/// The lifetimes come from the types, however they are written: here most of them are left out.
#[test]
fn borrowed_types_that_link_two_parameters() {
    // `f` may keep what the second one points to in the first one.
    refused_borrow("fn f<'a>(x: &Held<'a>, y: &'a str) { x.0.set(y) }", &["`x`", "`y`", "`'a`"]);
    refused_borrow("fn f<'a>(x: &mut Reader<'a>, y: Cut<'a>) { x.rest = y.0 }", &["`x`", "`y`", "`'a`"]);
    refused_borrow("fn f<'a>(x: Cut<'a>, y: Cut<'a>) -> Cut<'a> { x }", &["more than one parameter"]);
    refused(
        "#[blood::visible] pub struct S<'a> { t: &'a str }
         impl<'a> S<'a> { pub fn keep(&mut self, t: &'a str) { self.t = t } }",
        &["`S::keep`", "`self`", "`t`", "skip"],
    );
    // The same within one parameter: such a value can keep a borrow of itself, and Rust then lends it forever.
    refused_borrow("fn f<'a>(x: &'a Held<'a>) {}", &["`x`", "`'a`", "twice"]);
}

/// `Copy` values are inline in Blood, and the one that is lent may be a temporary.
#[test]
fn results_borrowed_from_a_borrowed_value() {
    let copy = "#[blood::visible] #[derive(Clone, Copy)] pub struct S<'a> { t: &'a str }";
    for result in ["&str", "S<'_>", "S", "Option<S<'_>>"] {
        let method = format!("impl S<'_> {{ pub fn f(&self) -> {result} {{ loop {{}} }} }}");
        refused(&format!("{copy} {method}"), &["`S::f`", "borrows from `self`", "`Copy`", "S<'a>"]);
    }
}

/// Only a `Copy` value can hand out what it borrows itself.
#[test]
fn borrows_that_are_passed_on() {
    for parameter in ["Reader<'a>", "&Reader<'a>"] {
        let function = format!("fn f<'a>(x: {parameter}) -> &'a str {{ x.rest }}");
        refused_borrow(&function, &["`x`", "passes on", "not `Copy`"]);
    }
    refused_borrow("fn f<'a>(x: &mut Cut<'a>) -> Cut<'a> { *x }", &["`x`", "&mut"]);
    refused_borrow("fn f<'a>(x: &mut Reader<'a>) -> &'a str { x.rest }", &["`x`", "&mut"]);
}

/// Rust would lend these exclusively for as long as the value lives. Blood would lend them to be read.
#[test]
fn types_borrowed_from_a_mutable_parameter() {
    refused_borrow("fn f(x: &mut Obj) -> Reader<'_> { loop {} }", &["`x`", "&mut"]);
    refused_borrow("fn f(x: &mut Obj) -> Option<Cut<'_>> { loop {} }", &["`x`", "&mut"]);
    refused_borrow("fn f(x: &mut [u8]) -> Cut<'_> { loop {} }", &["`x`", "&mut"]);
}

/// Whoever has such a value is the only one to use what it points to, and Blood cannot promise that.
#[test]
fn types_that_hold_an_exclusive_borrow() {
    let inner = "pub struct Inner<'a>(Option<&'a mut u8>);";
    for field in ["&'a mut Vec<u8>", "Inner<'a>", "Vec<Inner<'a>>", "std::slice::IterMut<'a, u8>"] {
        let source = format!("{inner} #[blood::visible] pub struct S<'a> {{ f: {field} }}");
        refused(&source, &["`S`", "`&mut`", "only one"]);
    }
    refused(
        "#[blood::visible] pub struct S<'a> { f: std::cell::RefMut<'a, u8> }",
        &["`S`", "`&mut`", "only one"],
    );
}

#[test]
fn borrowed_types_for_static() {
    refused_borrow("fn f() -> Cut<'static> { Cut(\"\") }", &["'static"]);
    refused_borrow("fn f(x: Cut<'static>) {}", &["`x`", "'static"]);
    refused_borrow("fn f(x: &Held<'static>) {}", &["`x`", "'static"]);
    refused(
        "#[blood::visible] pub struct S<'a> { t: &'a str }
         impl S<'static> { pub fn text(&self) -> &str { self.t } }",
        &["`S::text`", "`self`", "'static"],
    );
}

/// A type in a signature promises that it is well-formed. That can make one lifetime outlive another without a
/// word about it, and the function may use it: each of these keeps `y` for longer than it is lent.
#[test]
fn lifetimes_that_the_types_link() {
    let held = "fn f<'a, 'b>(x: &Held<'a>, y: &'b str) -> Result<(), &'a &'b str> { x.0.set(y); Ok(()) }";
    refused_borrow(held, &["`'b`", "outlives", "`'a`"]);
    let kept = "std::thread_local!(static KEPT: Cell<&'static str> = Cell::new(\"\"));";
    let source = format!(
        "use std::cell::Cell; {kept}
         #[blood::visible] pub fn f<'b>(y: &'b str) -> Result<(), &'static &'b str> {{ KEPT.set(y); Ok(()) }}"
    );
    refused(&source, &["`f`", "`'b`", "outlives", "'static"]);
    let source = format!(
        "use std::cell::Cell; {kept}
         #[blood::visible] pub struct Forever<'a>(&'a str) where 'a: 'static;
         #[blood::visible] pub fn f<'b>(y: &'b str) -> Forever<'b> {{ KEPT.set(y); Forever(y) }}"
    );
    refused(&source, &["`f`", "`'b`", "outlives", "'static"]);
}

/// In Blood the type of a value says what it borrows from.
#[test]
fn borrowed_types_with_two_owners() {
    refused(
        "#[blood::visible] pub struct A { t: String }
         #[blood::visible] pub struct B { t: String }
         #[blood::visible] #[derive(Clone, Copy)] pub struct Cut<'a>(&'a str);
         #[blood::visible] #[derive(Clone, Copy)] pub struct Part<'a>(&'a str);
         impl<'a> Cut<'a> { pub fn part(&self) -> Part<'a> { Part(self.0) } }
         #[blood::visible] pub fn cut(x: &A) -> Cut<'_> { Cut(&x.t) }
         #[blood::visible] pub fn part(x: &B) -> Option<Part<'_>> { Some(Part(&x.t)) }",
        // `Cut::part` passes on what `cut` borrows.
        &["`Part`", "`A`", "`B`", "`part`", "`Cut::part`"],
    );
}

#[test]
fn borrowed_types_inside_other_types() {
    refused_borrow("fn f(x: Option<Cut<'_>>) {}", &["`x`", "Option<Cut<'_>>"]);
    refused_borrow("fn f(x: &[Cut<'_>]) {}", &["`x`", "cannot be the element of a slice"]);
    refused_borrow("fn f(x: &Obj) -> Vec<Cut<'_>> { vec![] }", &["Vec<Cut<'_>>"]);
    refused(
        "pub struct S<'a>(&'a str); #[blood::visible] pub fn f(x: S<'_>) {}",
        &["`f`", "`S<'_>`", "blood::visible"],
    );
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
    refused("#[blood::expose] pub struct S;", &["blood::expose", "pub use"]);
    refused("#[blood::visible] pub use std::fs::File;", &["blood::visible"]);
    refused("#[blood::expose] pub use std::fs::*;", &["blood::expose", "one type"]);
    refused("#[blood::expose] pub use std::fs::{File, Metadata};", &["blood::expose", "one type"]);
    for arguments in
        ["(open)", "()", "(methods = open)", "(methods = [a b])", "(methods = [a], b)", " = \"a\""]
    {
        let source = format!("#[blood::expose{arguments}] pub use std::fs::File;");
        refused(&source, &["blood::expose", "methods = [first, second]"]);
    }
    refused(
        "#[blood::expose(methods = [len])] #[blood::expose] pub use std::fs::File;",
        &["blood::expose", "twice"],
    );
    refused("#[blood::expose(methods = [len, len])] pub use std::fs::File;", &["`len`", "twice"]);
}

#[test]
fn types_that_cannot_be_visible() {
    refused("#[blood::visible] pub struct S<T> { pub t: T }", &["`S`", "generic"]);
    refused("#[blood::visible] pub struct S<'a, 'b>(&'a str, &'b str);", &["`S`", "more than one lifetime"]);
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
    refused(
        "#[blood::expose] pub use std::fs::File;
         #[blood::visible] pub struct File2 { pub x: u8 }
         mod m { #[blood::visible] pub struct File { pub x: u8 } } pub use m::File as Mine;",
        &["`File`", "same name in Blood"],
    );
}

#[test]
fn types_that_cannot_be_exposed() {
    refused("#[blood::expose] pub use std::vec::Vec;", &["`Vec`", "generic"]);
    refused("#[blood::expose] pub use std::fmt::Formatter;", &["`Formatter`", "`&mut`"]);
    refused("#[blood::expose] pub use std::arch::x86_64::__m128i;", &["`__m128i`", "16", "bad.rs:1"]);
    refused("#[blood::expose] pub use std::path::Path;", &["`Path`", "size"]);
    refused("#[blood::expose] pub use std::fs::copy;", &["`copy`", "struct or enum"]);
    refused("#[blood::expose] pub use std::fmt::Display;", &["`Display`", "struct or enum"]);
    refused("#[blood::expose] pub use std::fs;", &["`fs`", "struct or enum"]);
    refused(
        "mod m { pub struct S { v: u8 } } #[blood::expose] pub use m::S;",
        &["`S`", "of this crate", "blood::visible"],
    );
    refused(
        "#[blood::expose] pub use std::fs::File; #[blood::expose] pub use std::fs::File as Other;",
        &["`Other`", "`File`", "already exposed"],
    );
    refused("mod m { mod n { #[blood::expose] pub use std::fs::File; } }", &["`File`", "crate root"]);
}

/// Advice that cannot be followed is worse than none.
#[test]
fn listed_method_of_a_foreign_type_that_owns_text() {
    let dir = fresh_dir("foreign-text");
    let library = "pub struct T { pub text: String } impl T { pub fn len(&self) -> u8 { 0 } }";
    write_crate(&dir, "library", "", &[("src/lib.rs", library)]);
    let source = "#[blood::expose(methods = [len])] pub use library::T;";
    let krate =
        write_crate(&dir, "consumer", "library = { path = \"../library\" }", &[("src/lib.rs", source)]);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    let message = stderr(&out);
    assert!(!out.status.success());
    for want in ["`T::len`", "all fields of `T` are public", "struct of your own with a private field"] {
        assert!(message.contains(want), "no {want} in\n{message}");
    }
    assert!(!message.contains("free function") && !message.contains("`&str`"), "{message}");
}

/// The same crate has to mean the same on every target. This one needs no standard library, so it gets past
/// the analysis for targets that are not installed: `R` is plain data there, too, and not an object.
#[test]
fn types_do_not_depend_on_the_target() {
    let source = r#"
        #![feature(no_core, lang_items, rustc_attrs, auto_traits)]
        #![allow(internal_features)]
        #![no_core]
        #[lang = "pointee_sized"] pub trait PointeeSized {}
        #[lang = "meta_sized"] pub trait MetaSized: PointeeSized {}
        #[lang = "sized"] pub trait Sized: MetaSized {}
        #[lang = "legacy_receiver"] pub trait LegacyReceiver {}
        #[lang = "copy"] pub trait Copy {}
        #[lang = "freeze"] pub unsafe auto trait Freeze {}
        #[lang = "global_alloc_ty"] pub struct Global;
        #[rustc_diagnostic_item = "Vec"] pub struct Vec<T, A = Global> { p: *const T, a: A }
        #[blood::visible] pub struct R { pub sizes: Vec<usize>, pub offsets: Vec<isize> }
        #[blood::visible] pub fn f(x: R) { loop {} }
    "#;
    for target in ["x86_64-unknown-linux-gnu", "i686-unknown-linux-gnu", "wasm32-unknown-unknown"] {
        refused_with(&["--target", target], source, &["`f`", "`R`", "owns a text or a list"]);
    }
}

/// Advice that cannot be followed is worse than none.
#[test]
fn foreign_types_that_cannot_be_named() {
    let dir = fresh_dir("private");
    let library = "mod private { pub struct Hidden(u8); } pub struct T(u8);
        impl T { pub fn hidden(&self) -> private::Hidden { loop {} } }";
    write_crate(&dir, "library", "", &[("src/lib.rs", library)]);
    let source = "#[blood::expose(methods = [hidden])] pub use library::T;";
    let dependency = "library = { path = \"../library\" }";
    let krate = write_crate(&dir, "consumer", dependency, &[("src/lib.rs", source)]);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    let message = stderr(&out);
    assert!(!out.status.success());
    assert!(message.contains("`T::hidden`") && message.contains("private::Hidden`"), "{message}");
    assert!(message.contains("private to its crate") && !message.contains("re-export"), "{message}");
}

/// A listed method has to cross, or the list promises something that is not there.
#[test]
fn listed_methods_that_cannot_cross() {
    refused(
        "#[blood::expose(methods = [open])] pub use std::fs::File;",
        &["`File::open`", "generic", "free function", "bad.rs:1"],
    );
    refused(
        "#[blood::expose(methods = [sync_all, metadata])] pub use std::fs::File;",
        &["`File::metadata`", "`Metadata`", "free function", "methods"],
    );
    refused("#[blood::expose(methods = [opn])] pub use std::fs::File;", &["`File`", "`opn`"]);
    // `clone` comes from a trait.
    refused("#[blood::expose(methods = [clone])] pub use std::time::Instant;", &["`clone`", "trait"]);
}

/// A type of another crate is exposed, not marked.
#[test]
fn foreign_types_that_are_not_exposed() {
    refused(
        "#[blood::visible] pub fn f(x: &std::fs::File) {}",
        &["`f`", "`File`", "#[blood::expose] pub use"],
    );
}

/// Flags such as `RUSTFLAGS=-Cpanic=abort` win over the profile that `cargo blood build` sets.
#[test]
fn panics_have_to_unwind() {
    refused_with(&["-Cpanic=abort"], "#[blood::visible] pub fn f() {}", &["panic", "unwind", "RUSTFLAGS"]);
}
