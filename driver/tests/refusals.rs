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
         #[blood::visible] pub struct Keeps<'a> {{ v: Vec<&'a str> }}
         pub struct Hidden; pub use std::{{rc::Rc, sync::Arc}};
         #[blood::visible] {signature} {{ loop {{}} }}"
    );
    refused(&source, &[&["`f`"], want].concat());
}

#[test]
fn types_that_cannot_cross() {
    refused_fn("pub fn f() -> Vec<Obj>", &["`Vec<Obj>`", "`Obj`, which has a private field"]);
    refused(
        "#[blood::visible] pub struct S { v: u8 } impl S { pub fn list(&self) -> Vec<S> { vec![] } }",
        &["`S::list`", "`Vec<S>`", "skip"],
    );
    refused_fn("pub fn f(x: i128)", &["i128"]);
    refused_fn("pub fn f(x: Hidden)", &["Hidden", "blood::visible"]);
    refused_fn("pub fn f(x: Option<&mut Obj>)", &["`x`", "`&mut`", "inside an `Option`"]);
    refused_fn("pub fn f(x: Option<&mut [u8]>)", &["`x`", "`&mut`", "inside an `Option`"]);
    refused_fn("pub fn f(x: Option<&P>)", &["`x`", "without the `&`"]);
    refused_fn("pub fn f(x: &Option<Obj>)", &["Option<Obj>"]);
    refused_fn("pub fn f(x: &mut P)", &["&mut P"]);
    refused_fn("pub fn f(x: &mut str)", &["`&mut str`"]);
    refused_fn("pub fn f(x: &&str)", &["`&&str`", "without the first `&`"]);
    refused_fn("pub fn f(x: &mut &[u8])", &["`&mut &[u8]`", "without the first `&`"]);
    refused_fn("pub fn f(x: &mut Obj) -> Option<&mut P>", &["`&mut P`", "offer a function"]);
    refused_fn("pub fn f(x: &mut [u8]) -> &mut [u8]", &["borrows from `x`", "`&mut` slice. Take a `&` slice"]);
    let lent = "#[blood::visible] pub struct Lent<'a>(&'a str);";
    refused(
        &format!("{lent} #[blood::visible] pub fn f(x: &str) -> Result<u8, Lent<'_>> {{ Ok(1) }}"),
        &["`f`", "the error `Lent<'_>` borrows", "a value of its own"],
    );
    refused_fn("pub fn f() -> impl Copy", &["impl Copy"]);
}

/// Data crosses as a copy, so a change of it would be lost.
#[test]
fn changes_of_data() {
    let named = "#[blood::visible] pub struct Named { pub id: u8, pub text: Option<String> }";
    for ty in ["Vec<String>", "Vec<char>", "Named"] {
        let source = format!("{named} #[blood::visible] pub fn f(x: &mut {ty}) {{}}");
        refused(&source, &["`f`", "`x`", &format!("`&mut {ty}`"), "change a copy", "only objects, texts"]);
    }
    let kept = "pub fn f<'a>(all: &mut Vec<u8>, text: &'a mut String) -> &'a str";
    refused_fn(kept, &["borrows from `text`", "crosses as a copy"]);
    refused_fn("pub fn f(text: Option<&mut String>)", &["`text`", "inside an `Option`"]);
    let method = "impl Named { pub fn grow(&mut self) {} }";
    refused(&format!("{named} {method}"), &["`Named::grow`", "`&mut Named`", "change a copy", "skip"]);
    let borrow = "#[blood::visible] pub fn f(x: &Named) -> &str { loop {} }";
    refused(&format!("{named} {borrow}"), &["`f`", "borrows from `x`", "crosses as a copy"]);
    let source =
        format!("{named} #[blood::visible] pub fn f(x: &'static str) -> Option<&'static Named> {{ None }}");
    refused(&source, &["`f`", "'static"]);
    let source = format!("{named} #[blood::visible] pub fn f(x: &str) -> Option<&Named> {{ None }}");
    refused(&source, &["`f`", "`&Named`", "stays in Rust"]);
}

/// The wrappers would borrow the fields, which may be at any address.
#[test]
fn packed_data() {
    let packed = "#[blood::visible] #[repr(C, packed)] pub struct Packed { pub a: u8, pub b: u32 }";
    for function in ["f() -> Vec<Packed>", "f(x: Option<Box<Packed>>)", "f() -> Option<Vec<Packed>>"] {
        let source = format!("{packed} #[blood::visible] pub fn {function} {{ loop {{}} }}");
        refused(&source, &["`f`", "`Packed`", "is packed"]);
    }
}

#[test]
fn parts_that_are_no_data() {
    let of = |element: &str, why: &[&str]| {
        for list in [format!("Vec<{element}>"), format!("Box<{element}>")] {
            let shown = format!("it holds a `{element}`");
            refused_fn(&format!("pub fn f() -> {list}"), &[&[&*format!("`{list}`"), &*shown], why].concat());
            refused_fn(&format!("pub fn f(x: {list})"), &[&[&*shown], why].concat());
        }
    };
    of("i128", &[]);
    of("&'static str", &["is a borrow, and data owns all its parts"]);
    of("Box<str>", &[]);
    of("Hidden", &["mark it `#[blood::visible]`"]);
    of("(u8, u8, u8, u8, u8)", &["has more than four parts"]);
    of("[String; 0]", &["is empty"]);
    of("[String; 33]", &["use a `Vec`"]);
    of("Rc<u8>", &["is shared by all who hold it", "a copy", "As an object it needs a name"]);
    of("Arc<u8>", &["is shared by all who hold it"]);
    refused_fn("pub fn f(x: std::collections::HashMap<u32, Obj>)", &["`Obj`", "private field"]);
    let hasher = "pub struct Seeded(u64);
        impl std::hash::BuildHasher for Seeded { type Hasher = std::hash::DefaultHasher; fn build_hasher(&self) -> Self::Hasher { loop {} } }";
    for ty in ["HashMap<u8, u8, Seeded>", "HashSet<u8, Seeded>"] {
        let function = format!("#[blood::visible] pub fn f(x: std::collections::{ty}) {{}}");
        refused(&format!("{hasher} {function}"), &["`f`", ty, "no `Default`"]);
    }
    refused_fn(
        "pub fn f() -> std::collections::BTreeMap<[u8; 2], u8>",
        &["`[u8; 2]`", "cannot be a key in Blood"],
    );
    refused(
        "#[blood::visible] pub enum Never {} #[blood::visible] pub fn f(x: Vec<Never>) {}",
        &["`f`", "`Never`", "no variants"],
    );
}

/// `data` promises that Blood sees all of a type, so the first part that it cannot see is an error, with the way to it.
#[test]
fn types_marked_as_data() {
    refused(
        "#[blood::visible(data)] pub struct S { pub a: u8, b: Vec<u8> }",
        &["`S`", "marked as `data`, but it has a private field", "blood::expose(as = Type)"],
    );
    refused(
        "#[blood::visible(data)] pub struct S { pub a: Vec<T> }
         pub struct T { pub u: Vec<U> }
         pub enum U { A(std::sync::Arc<u8>) }",
        &["`S`", "holds a `Arc<u8>` (through `S.a`, `T.u`, `U::A.0`)", "is shared", "or remove `data`"],
    );
    refused("#[blood::expose(data)] pub use std::time::Duration;", &["`Duration`", "private field"]);
}

/// A type that crosses as another one is converted by code of the crate.
#[test]
fn types_that_cross_as_another_one() {
    let expose = "#[blood::expose(as = Num)] pub use std::time::Instant;";
    let num = "#[blood::visible] pub struct Num { pub x: u64 }";
    let from = "impl From<&Instant> for Num { fn from(_: &Instant) -> Num { loop {} } }";
    let wanted =
        &["`Instant` cannot cross as `Num`", "`impl From<&Instant> for Num`", "`impl From<Num> for Instant`"];
    refused(&format!("{expose} {num}"), wanted);
    // One that Rust only gives needs no way back.
    let takes = [
        "#[blood::visible] pub fn f(x: Instant) {}",
        "#[blood::visible] pub fn f(x: Vec<Option<Instant>>) {}",
        "#[blood::visible] pub struct Two { pub at: Instant } #[blood::visible] pub fn f(x: &Two) {}",
        "#[blood::visible] pub fn f(x: impl Fn(Instant) -> Instant) {}",
    ];
    for takes in takes {
        refused(&format!("{expose} {num} {from} {takes}"), &["`f`", "crosses to Blood only", "Instant"]);
    }
    refused(
        "#[blood::expose(as = Num)] pub use std::time::Instant; #[blood::visible] pub struct Num { x: Vec<u8> }",
        &["`Instant` cannot cross as `Num`"],
    );
    // A `pub type` names one type of another crate.
    let own = "pub struct Own<T>(T);";
    let of_type = [
        "pub type Any<T> = std::num::Wrapping<T>;",
        "pub type Mine = Own<u8>;",
        "pub type Loan<'a> = std::slice::Iter<'a, u8>;",
    ];
    for alias in of_type {
        refused(
            &format!("#[blood::expose(as = Num)] {alias} {own} {num}"),
            &["cannot cross as another type", "with all its parameters"],
        );
    }
    refused(
        &format!("#[blood::expose(as = Num)] pub type Small = std::num::Wrapping<u32>; {num}"),
        &["`Small` cannot cross as `Num`", "`impl From<&Small> for Num`"],
    );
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
    // `std::io::Error` can be `IoError`, too.
    let both = "#[blood::visible] pub struct Error { pub code: u8 }
        #[blood::visible] pub struct IoError { pub code: u8 }";
    refused(&format!("{both} {}", f("std::io::Error")), &["`f`", "io::Error`", "`Error`", "String"]);
    let taken = "#[blood::visible] pub struct Message { pub code: u8 }";
    refused(&format!("{taken} {}", f("String")), &["`f`", "`Message`"]);
    let other = "pub mod m { #[derive(Debug)] pub struct Error { code: u8 } }
        #[blood::visible] pub fn g() -> Result<u8, m::Error> { loop {} }";
    let taken = "#[blood::visible] pub struct MError { pub code: u8 }";
    refused(&format!("{} {other} {taken}", f("std::io::Error")), &["`g`", "m::Error`", "`Error`", "`f`"]);
    let dir = fresh_dir("errors_with_modules");
    let out = compile(&dir, "good", &[], &format!("{} {other}", f("std::io::Error")));
    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn functions_that_cannot_cross() {
    refused_fn("pub fn f<T: std::fmt::Binary>(x: T)", &["`T: Binary`", "free function"]);
    refused_fn("pub fn f(x: impl std::fmt::Octal)", &["Octal`"]);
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
    refused_fn("pub fn f(x: &'static str)", &["'static"]);
    refused_fn("pub fn f<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str", &["bound"]);
    refused_fn("pub fn f<'a>(x: &'a str) where 'a: 'static", &["bound"]);
    // `x` is decoded into the wrapper's own stack frame: the result would dangle.
    refused(
        "#[blood::visible] pub struct P { pub a: u8 }
         impl P { pub fn all(&self) -> &[u8] { std::slice::from_ref(&self.a) } }",
        &["`P::all`", "borrows from `self`"],
    );
}

/// With one lifetime for both, a method could keep `y` inside `x`, if `x` has a place that is fixed to it.
#[test]
fn lifetimes_that_link_two_parameters() {
    refused(
        "use std::cell::Cell;
         #[blood::visible] pub struct S<'a> { v: Cell<&'a [u8]> }
         impl<'a> S<'a> { pub fn keep(&self, n: u8, text: &'a [u8]) { self.v.set(text) } }",
        &["`S::keep`", "`self`", "`text`", "`'a`", "lifetime of its own", "skip"],
    );
    refused(
        "#[blood::visible] pub struct S<'a> { v: &'a dyn Fn(&'a str) }
         impl<'a> S<'a> { pub fn keep(&self, text: &'a str) { (self.v)(text) } }",
        &["`S::keep`", "`self`", "`text`"],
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

/// [`refused_fn`] for one on types with a lifetime: `Cut` is `Copy`, `Reader` is not, and `Held` can take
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
    refused(
        "#[blood::visible] pub struct S<'a> { t: &'a str }
         impl<'a> S<'a> { pub fn keep(&mut self, t: &'a str) { self.t = t } }",
        &["`S::keep`", "`self`", "`t`", "skip"],
    );
    // Behind the `&mut` that a value holds is a place to keep it in, too.
    refused(
        "#[blood::visible] pub struct S<'a, 'b> { all: &'a mut Vec<&'b str> }
         impl<'a, 'b> S<'a, 'b> { pub fn add(&mut self, t: &'b str) { self.all.push(t) } }",
        &["`S::add`", "`self`", "`t`", "`'b`"],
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

/// Blood lets others read a list that lends, and an object could change it meanwhile.
#[test]
fn objects_borrowed_from_a_mutable_slice() {
    refused_borrow("fn f(x: &mut [u8]) -> Cut<'_> { loop {} }", &["`x`", "`&mut` slice", "Take a `&` slice"]);
    refused_borrow("fn f(x: &mut [u8]) -> Option<Reader<'_>> { loop {} }", &["`x`", "`&mut` slice"]);
}

#[test]
fn borrowed_types_for_static() {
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

#[test]
fn borrowed_types_inside_other_types() {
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
    refused_fn("pub fn f(x: &[&[u8]])", &["&[u8]"]);
}

/// Rust gets a list of texts that is made for the call, so nothing may stay behind that borrows one of them.
#[test]
fn texts_are_lent_for_the_call() {
    refused_fn("pub fn f<'a>(x: &[&'a str]) -> &'a str", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f<'a>(x: &'a [&str]) -> Option<&'a str>", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f(x: &[&'static str])", &["`x`", "`'static`"]);
    refused_fn("pub fn f(x: &mut [&str])", &["&str"]);
    refused_fn("pub fn f<'a>(x: &[&'a str], y: &mut Keeps<'a>)", &["`'a`", "`x`", "`y`"]);
    refused_fn("pub fn f() -> Vec<&'static str>", &["&"]);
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
    refused("#[blood::expose] pub use std::fs::*;", &["blood::expose", "one item"]);
    refused("#[blood::expose] pub use std::fs::{File, Metadata};", &["blood::expose", "one item"]);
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
    refused("#[blood::visible] pub struct S<'a, T>(&'a T);", &["`S`", "generic"]);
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

/// Nobody can rename a type of another crate. It gets another name where it is exposed.
#[test]
fn foreign_types_get_another_name() {
    let own = "#[blood::visible] pub struct File { pub x: u8 }";
    let foreign = "pub mod m { #[blood::expose] pub use std::fs::File; }";
    let advice = "`#[blood::expose] pub use std::fs::File as Other;`";
    for source in [format!("{own} {foreign}"), format!("{foreign} {own}")] {
        refused(&source, &["`File` has the same name in Blood as", advice]);
    }
    let two = "pub mod a { #[blood::expose] pub type T = std::rc::Rc<u8>; } pub mod b { #[blood::expose] pub type T = std::rc::Rc<u16>; }";
    refused(two, &["`T` has the same name in Blood", "rename one"]);
    // The advice works.
    let dir = fresh_dir("renamed");
    let source = format!("{own} pub mod m {{ #[blood::expose] pub use std::fs::File as Other; }}");
    let out = compile(&dir, "good", &[], &source);
    assert!(out.status.success(), "{}", stderr(&out));

    // The name of a generic type is made from its arguments.
    let list =
        "pub struct List<T> { pub items: Vec<T> } #[blood::visible(data)] pub struct All { pub x: List<u8> }";
    let f = "#[blood::visible] pub fn f() -> All { loop {} }";
    let taken = "#[blood::visible] #[allow(non_camel_case_types)] pub struct List_u8 { pub x: u8 }";
    refused(
        &format!("{list} {f} {taken}"),
        &["needs the name `List_u8` in Blood", "`#[blood::expose] pub type Other = List<u8>;`"],
    );
    let other = "#[blood::expose] pub type Other = List<u8>;";
    let out = compile(&dir, "better", &[], &format!("{list} {f} {taken} {other}"));
    assert!(out.status.success(), "{}", stderr(&out));

    // The text of an error is named like the error, which has no other place for a name.
    let error = "#[blood::visible] pub fn f() -> Result<u8, std::io::Error> { loop {} }
        #[blood::visible] pub struct IoError { pub code: u8 }";
    let taken = "#[blood::visible] pub struct Error { pub code: u8 }";
    refused(&format!("{error} {taken}"), &["rename `Error`, or return another error, such as a `String`"]);
    let taken = "pub mod m { #[blood::expose] pub use std::fmt::Error; }";
    refused(&format!("{error} {taken}"), &["`#[blood::expose] pub use std::fmt::Error as Other;`"]);
}

/// What a tuple with a borrow in it cannot hold, and where it cannot stand.
#[test]
fn tuples_that_cannot_cross() {
    refused_fn("pub fn f(x: &Obj) -> &(u8, Obj)", &["(u8, Obj)", "stays in Rust"]);
    refused_fn("pub fn f(x: (u8, Obj))", &["(u8, Obj)", "only a result can do"]);
    refused_fn("pub fn f(x: &mut Obj) -> (u8, &mut Obj)", &["`&mut Obj`", "is `&mut`", "without the tuple"]);
    refused_fn(
        "pub fn f(x: &str) -> (&str, Vec<String>)",
        &["`Vec<String>`", "data of any size", "functions of their own"],
    );
    refused_fn("pub fn f(x: &str) -> (&str, u8, u8, u8, u8)", &["has more than four parts"]);
    refused_fn("pub fn f(x: &str) -> (&str, Hidden)", &["it holds a `Hidden`", "blood::visible"]);
    refused_fn(
        "pub fn f(x: (&str, u8))",
        &["`x`", "holds an object, a borrow or a value of a type parameter"],
    );
    refused_fn(
        "pub fn f(x: Option<(&str, u8)>)",
        &["`x`", "holds an object, a borrow or a value of a type parameter"],
    );
    refused_fn("pub fn f(x: &mut (u8, u8))", &["`x`", "change a copy"]);
    refused_fn("pub fn f(x: &mut [(u8, u8)])", &["(u8, u8)", "element of a slice"]);
    refused_fn("pub fn f(x: &mut [char])", &["`char`", "element of a slice"]);
    refused_fn("pub fn f(x: &Obj) -> &Option<Obj>", &["stays in Rust"]);
    refused_fn(
        "pub fn f<'a>(x: std::borrow::Cow<'a, str>) -> &'a str",
        &["borrows from `x`", "crosses as a copy"],
    );
    refused_fn("pub fn f(x: &'static [String])", &["`x`", "'static"]);
}

#[test]
fn types_that_cannot_be_exposed() {
    refused("#[blood::expose] pub use std::vec::Vec;", &["`Vec`", "generic"]);
    refused("#[blood::expose] pub use std::path::Path;", &["`Path`", "size"]);
    refused("#[blood::expose] pub use std::io::copy;", &["`std::io::copy`", "`R: Read`"]);
    refused("#[blood::expose(data)] pub use std::thread::yield_now;", &["`yield_now`", "only a type"]);
    refused("#[blood::expose] pub use std::fmt::Display;", &["`Display`", "struct, enum or function"]);
    refused("#[blood::expose] pub use std::fs;", &["`fs`", "struct, enum or function"]);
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

/// The same crate has to mean the same on every target. This one needs no standard library, so it gets past
/// the analysis for targets that are not installed: `R` is data there, too, and not an object.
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
        #[blood::visible] pub fn f(x: &mut R) { loop {} }
    "#;
    for target in ["x86_64-unknown-linux-gnu", "i686-unknown-linux-gnu", "wasm32-unknown-unknown"] {
        refused_with(&["--target", target], source, &["`f`", "`&mut R`", "change a copy"]);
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
        "#[blood::expose(methods = [args])] pub use std::process::Command;",
        &["`Command::args`", "generic", "free function", "bad.rs:1"],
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

/// Blood has the type, and no list of it.
#[test]
fn an_ordering_that_is_exposed_or_in_a_list() {
    refused(
        "#[blood::expose] pub use std::cmp::Ordering;",
        &["`Ordering` needs no mark: Blood has this type"],
    );
    refused(
        "#[blood::visible] pub fn f() -> Vec<std::cmp::Ordering> { Vec::new() }",
        &["crosses alone, in an `Option` or in a tuple: use an enum of the crate's own, or a number"],
    );
}

/// The wrappers write the type of a map down, hasher included. A crate that only another crate depends on has no name there.
#[test]
fn types_of_a_crate_that_is_no_dependency() {
    let dir = fresh_dir("far");
    let library = |name: &str, source: &str, options: &[&str]| {
        let file = dir.join(format!("{name}.rs"));
        std::fs::write(&file, source).unwrap();
        let out = std::process::Command::new(BLOOD_RUSTC)
            .args(["rustc", "--edition=2024", "--crate-type=rlib", "--out-dir"])
            .arg(&*dir)
            .args(options)
            .arg(&file)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        dir.join(format!("lib{name}.rlib")).display().to_string()
    };
    let far = library("far", "pub type Hasher = std::hash::BuildHasherDefault<Far>; #[derive(Default)] pub struct Far(u64);
         impl std::hash::Hasher for Far { fn finish(&self) -> u64 { self.0 } fn write(&mut self, all: &[u8]) { self.0 += all.len() as u64 } }", &[]);
    let search = format!("-L{}", dir.display());
    let map = "pub type Map = std::collections::HashMap<String, u32, far::Hasher>;";
    let with_far = [&*search, "--extern", &*format!("far={far}")];
    let near = library("near", map, &with_far);
    let open = library("open", &format!("{map} pub use far::Far;"), &with_far);
    let source = |near: &str| format!("#[blood::visible] pub fn all() -> {near}::Map {{ loop {{}} }}");
    let only_near = [&*search, "--extern", &*format!("near={near}")];
    let out = compile(&dir, "bad", &only_near, &source("near"));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    for part in [
        "`all` cannot be exposed",
        "Far",
        "is of a crate that this one does not depend on",
        "to the dependencies",
    ] {
        assert!(stderr(&out).contains(part), "no `{part}` in {}", stderr(&out));
    }
    // What the other crate exports again has a name.
    let with_open = [&*search, "--extern", &*format!("open={open}")];
    let out = compile(&dir, "again", &with_open, &source("open"));
    assert!(out.status.success(), "{}", stderr(&out));
    // Also if the dependencies give it another one than it has itself.
    let other = [&*search, "--extern", &*format!("close={near}"), "--extern", &*format!("away={far}")];
    let out = compile(&dir, "good", &other, &source("close"));
    assert!(out.status.success(), "{}", stderr(&out));
}
