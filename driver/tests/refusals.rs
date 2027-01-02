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
    refused(
        "#[blood::visible] pub struct S { v: u8 } impl S { pub fn list(&self) -> &Vec<S> { loop {} } }",
        &["`S::list`", "`&Vec<S>`", "skip"],
    );
    refused_fn("pub fn f(x: *const str)", &["*const str"]);
    refused_fn("pub fn f(x: Hidden)", &["Hidden", "blood::visible"]);
    refused_fn("pub fn f(x: Option<&mut Option<Obj>>)", &["`x`", "change a copy"]);
    refused_fn("pub fn f<'a>(x: Option<&'a mut P>) -> Option<&'a str>", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f(x: Option<&(u8, Obj)>)", &["`x`", "without the `&`"]);
    refused_fn("pub fn f<'a>(x: Option<&'a P>) -> Option<&'a str>", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f<'a>(x: Option<&'a [String]>) -> &'a str", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f(x: Option<&'static Vec<String>>)", &["`x`", "'static"]);
    refused_fn("pub fn f(x: &Option<Obj>) -> Option<&Obj>", &["Option<Obj>"]);
    refused_fn("pub fn f(x: &Option<std::cell::Cell<u8>>)", &["Cell<u8>"]);
    refused_fn("pub fn f(x: &'static mut P)", &["`x`", "'static"]);
    refused_fn("pub fn f(x: &mut &str)", &["`&mut &str`", "without the first `&`"]);
    refused_fn("pub fn f(x: &mut str) -> &str", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f(x: &mut str) -> &mut str", &["`f`", "`&mut str`"]);
    refused_fn("pub fn f(x: &'static mut str)", &["`x`", "'static"]);
    // What the wrapper puts there itself is gone after the call.
    for function in [
        "f<'a>(x: &'a &str) -> &'a str",
        "f<'a>(x: &'a &'a str)",
        "f<'a>(x: &'a &str, to: &mut Keeps<'a>)",
        "f(x: &'static &str)",
        "f<'a>(x: &&'a str, y: &'a &str) -> &'a str",
    ] {
        refused_fn(&format!("pub fn {function}"), &["str`", "without the first `&`"]);
    }
    refused_fn("pub fn f(x: &mut &[u8])", &["`&mut &[u8]`", "without the first `&`"]);
    refused_fn("pub fn f(x: &mut Obj) -> Option<&mut Option<Obj>>", &["`&mut Option<Obj>`", "offer a function"]);
    refused_fn(
        "pub fn f(x: &mut [u8]) -> &mut [u8]",
        &["borrows from `x`", "`&mut` slice. Take a `&` slice"],
    );
    // An error borrows by the rules for a result.
    let lent = "#[blood::visible] pub struct Lent<'a>(&'a str); #[blood::visible] #[derive(Clone, Copy)] pub struct S(u8);";
    refused(
        &format!("{lent} impl S {{ pub fn f(&self) -> Result<u8, Lent<'_>> {{ Ok(1) }} }}"),
        &["`S::f`", "borrows from `self`", "`Copy`"],
    );
    refused(
        &format!("{lent} #[blood::visible] pub fn f<'a>(x: &[&'a str]) -> Result<u8, Lent<'a>> {{ Ok(1) }}"),
        &["`f`", "borrows from `x`", "crosses as a copy"],
    );
    refused_fn("pub fn f() -> impl Copy", &["impl Copy"]);
}

/// Of an object that is `Copy` Blood has the bytes, and data has them, too. Some things it still cannot be.
#[test]
fn copies_of_objects() {
    let types = "#[blood::visible] #[derive(Clone, Copy)] pub struct Bits(u32); \
                 #[blood::visible] #[derive(Clone, Copy)] pub struct At<'a>(&'a str);";
    let refused_fn = |f: &str, why: &[&str]| refused(&format!("{types} #[blood::visible] {f}"), why);
    // A closure could put a borrow into it that ends before it does.
    refused_fn("pub fn f(f: impl Fn(&mut At<'_>)) {}", &["`&mut At<'_>`", "ends too early"]);
    refused_fn("pub fn f<'a>(x: &'a str) -> Vec<At<'a>> { vec![At(x)] }", &["`Vec<At<'a>>`"]);
    refused_fn("pub fn f(x: &[At<'_>]) {}", &["`x`", "element of a slice"]);
    refused_fn("pub fn f(x: &mut [At<'_>]) {}", &["`x`", "element of a slice"]);
    refused_fn("pub fn f(x: &mut [Bits]) -> &mut Bits { &mut x[0] }", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f(x: &str) -> &(Bits, &mut Vec<u8>) { loop {} }", &["`f`"]);
    refused_fn("pub fn f() -> Vec<[Bits; 2]> { vec![] }", &["array of objects"]);
}

/// An object with one owner moves with the list that holds it, so Rust cannot only look at one.
#[test]
fn objects_in_data() {
    for of in ["Vec<Obj>", "Box<Vec<Obj>>", "Option<Vec<Obj>>", "(u8, Obj)", "std::collections::HashMap<u8, Obj>"] {
        refused_fn(&format!("pub fn f(x: &{of})"), &["`x`", "has objects in it", "take it by value"]);
    }
    refused_fn("pub fn f(x: &[Vec<Obj>])", &["`x`", "element of a slice"]);
    refused_fn("pub fn f(x: &mut Vec<Obj>)", &["`x`", "change a copy"]);
    refused_fn("pub fn f() -> Vec<[Obj; 2]>", &["array of objects"]);
    refused_fn("pub fn f(x: &Obj) -> Vec<&Obj>", &["is a borrow, and data owns all its parts"]);
    refused_fn("pub fn f<'a>(x: &'a str) -> Vec<Keeps<'a>>", &["`Vec<Keeps<'a>>`"]);
    refused_fn("pub fn f() -> std::collections::HashSet<Obj>", &["`Obj`"]);
}

/// Rust has the objects next to each other only while the call runs, and only what stays the same in both places.
#[test]
fn slices_of_objects() {
    refused_fn("pub fn f(x: &[Obj]) -> Option<&Obj>", &["borrows from `x`", "only during the call", "which one it is"]);
    refused_fn("pub fn f(x: &mut [Obj]) -> &mut [u8]", &["borrows from `x`", "only during the call"]);
    refused_fn("pub fn f<'a>(x: &[&'a Obj]) -> u8", &["`x`", "element of a slice"]);
    refused_fn("pub fn f(x: &[Keeps<'_>])", &["`Keeps<'_>`", "one by one"]);
    refused_fn("pub fn f(x: &'static [Obj])", &["'static"]);
    refused_fn("pub fn f(x: Option<(u8, &[Obj])>)", &["only a result can do"]);
    let kept = "#[blood::visible] pub struct Obj(Vec<u8>); #[blood::visible] pub struct Holds<'a>(&'a [Obj]);";
    for function in ["f(x: &[Obj]) -> Holds<'_> { Holds(x) }", "f<'a>(x: &'a [Obj], to: &mut Holds<'a>) { to.0 = x }"] {
        refused(&format!("{kept} #[blood::visible] pub fn {function}"), &["`f`", "`x`"]);
    }
    let counts = "#[blood::visible] pub struct Counts(std::cell::Cell<u8>);
        #[blood::visible] pub struct Within { all: [std::sync::atomic::AtomicU8; 2] }";
    for of in ["Counts", "Within"] {
        let function = format!("#[blood::visible] pub fn f(x: &[{of}]) {{}}");
        refused(&format!("{counts} {function}"), &["`x`", "can be changed behind a `&`"]);
        let function = format!("#[blood::visible] pub fn f(x: Option<&[{of}]>) {{}}");
        refused(&format!("{counts} {function}"), &["`x`", "can be changed behind a `&`"]);
    }
    let generic = "pub struct Inner<T>(Vec<T>); #[blood::expose] pub type Stack<T> = Inner<T>;";
    refused(&format!("{generic} #[blood::visible] pub fn f<T>(x: &[Inner<T>]) {{}}"), &["`x`", "has type parameters"]);
}

#[test]
fn methods_behind_a_type() {
    let refused_list = |methods: &str, want: &[&str]| {
        let inner = "pub struct Inner { v: u8 } impl Inner { pub fn grow(&mut self) {} pub fn end(self) {} fn own(&self) {} pub fn make() {} }";
        let outer = "pub struct Outer<T>(T); impl<T> std::ops::Deref for Outer<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }";
        refused(&format!("{inner} {outer} #[blood::expose({methods})] pub type Held = Outer<Inner>;"), want);
    };
    refused_list("methods = [grow]", &["`Held::grow`", "needs a `&mut`", "no `DerefMut`"]);
    refused_list("methods = [end]", &["`Held::end`", "its `self` is `Inner`", "only lends"]);
    refused_list("methods = [own]", &["`Held` has no public method `own`"]);
    refused_list("methods = [make]", &["`Held` has no public method `make`"]);
    // An `impl` for some lifetimes alone says nothing about the others.
    let some = "pub struct Short<'a, T>(&'a T); impl std::ops::Deref for Short<'static, Vec<u8>> { type Target = Vec<u8>; fn deref(&self) -> &Vec<u8> { self.0 } }
        #[blood::expose(methods = [len])] pub type Of<'a> = Short<'a, Vec<u8>>;";
    refused(some, &["`Of` has no public method `len`"]);
}

/// Data crosses as a copy. Rust can change that and Blood gets it back, but nothing can go on to borrow from it.
#[test]
fn changes_of_data() {
    let named = "#[blood::visible] pub struct Named { pub id: u8, pub text: Option<String> }";
    for ty in ["Vec<Obj>", "Option<Obj>", "(u8, Obj)", "std::ops::RangeInclusive<u8>"] {
        refused_fn(&format!("pub fn f(x: &mut {ty})"), &["`x`", &format!("`&mut {ty}`"), "change a copy"]);
    }
    for (ty, part) in [("Named", "u8"), ("Vec<Named>", "Named"), ("(u8, u8)", "u8"), ("u64", "u64")] {
        let source = format!("{named} #[blood::visible] pub fn f(x: &mut {ty}) -> &mut {part} {{ loop {{}} }}");
        refused(&source, &["`f`"]);
    }
    let kept = "pub fn f<'a>(all: &mut Vec<u8>, text: &'a mut String) -> &'a str";
    refused_fn(kept, &["borrows from `text`", "crosses as a copy"]);
    refused_fn("pub fn f<'a>(text: Option<&'a mut String>) -> Option<&'a str>", &["borrows from `text`", "crosses as a copy"]);
    let method = "impl Named { pub fn grow(&mut self) -> &mut u8 { &mut self.id } }";
    refused(&format!("{named} {method}"), &["`Named::grow`", "skip"]);
    let borrow = "#[blood::visible] pub fn f(x: &Named) -> &str { loop {} }";
    refused(&format!("{named} {borrow}"), &["`f`", "borrows from `x`", "crosses as a copy"]);
    let source =
        format!("{named} #[blood::visible] pub fn f(x: &'static Named) -> Option<&'static Named> {{ None }}");
    refused(&source, &["`f`", "'static"]);
    refused_fn("pub fn f(x: &mut Obj) -> &mut std::ops::RangeInclusive<u8>", &["RangeInclusive<u8>`", "offer a function"]);
    refused_fn("pub fn f(x: &mut Obj) -> Vec<&mut u64>", &["`&mut u64`", "data owns all its parts"]);
    refused_fn("pub fn f<T>(x: &mut Vec<T>) -> &mut u64", &["borrows from `x`", "only has during the call"]);
}

/// Rust gets the bytes of the object in an `Option` of its own, for the call.
#[test]
fn options_of_objects_behind_a_borrow() {
    let counts = "#[blood::visible] pub struct Counts(std::cell::Cell<u8>); #[blood::visible] pub struct Obj(Vec<u8>);";
    for function in [
        // A change would be lost.
        "f(x: &Option<Counts>)",
        // What the result borrows is gone.
        "f(x: &Option<Obj>) -> Option<&Obj>",
        "f(x: &Option<Obj>) -> &[u8]",
        "f(x: &'static Option<Obj>)",
        // A change does not come back.
        "f(x: &mut Option<Obj>)",
    ] {
        refused(&format!("{counts} #[blood::visible] pub fn {function} {{ loop {{}} }}"), &["`f`", "`x`", "Option<"]);
    }
}

/// The wrappers would borrow the fields, which may be at any address.
#[test]
fn packed_data() {
    let packed = "#[blood::visible] #[repr(C, packed)] pub struct Packed { pub a: u8, pub b: String }";
    for function in ["f() -> Vec<Packed>", "f(x: Option<Box<Packed>>)", "f() -> Option<Vec<Packed>>"] {
        let source = format!("{packed} #[blood::visible] pub fn {function} {{ loop {{}} }}");
        refused(&source, &["`f`", "`Packed`", "is packed"]);
    }
    // By value its fields move out of it, and behind a `&` nothing reads what is not `Copy`.
    let packed = "#[blood::visible] pub enum Kind { A, B } #[blood::visible] #[repr(packed)] pub struct Packed { pub a: u32, pub b: Kind }";
    for function in ["f(x: &str) -> &Packed", "f(x: &str) -> Option<&(u8, Packed)>", "f(g: impl Fn(&Packed))", "f(g: impl Fn(&mut Packed))"] {
        let source = format!("{packed} #[blood::visible] pub fn {function} {{ loop {{}} }}");
        refused(&source, &["`f`", "is packed"]);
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
    of("*const str", &[]);
    // A `Vec` of them as a result is a list of copies: `rust/src/copies`.
    let borrow = "is a borrow, and data owns all its parts";
    refused_fn("pub fn f() -> Box<&'static str>", &["it holds a `&'static str`", borrow]);
    // Blood gives texts of its own, and the wrapper borrows from them for the call.
    for list in ["Vec<&'static str>", "&[(&'static str, u8)]", "Option<(u8, &'static [u8])>", "std::collections::BTreeMap<&'static str, u8>"] {
        refused_fn(&format!("pub fn f(x: {list})"), &["`x` is borrowed for `'static`"]);
    }
    for list in ["Vec<&'a str>", "&[(&'a str, u8)]", "&'a [(&'a str, u8)]", "Option<&'a [&'a str]>", "&std::collections::BTreeMap<u8, &'a str>"] {
        refused_fn(&format!("pub fn f<'a>(x: {list}) -> &'a str"), &["its result borrows from `x`", "a copy"]);
        refused_fn(&format!("pub fn f<'a>(x: {list}) -> Option<(&'a str, u8)>"), &["its result borrows from `x`", "a copy"]);
        let keeps = format!("#[blood::visible] pub struct Names<'a>(Vec<&'a str>); #[blood::visible] pub fn f<'a>(n: &mut Names<'a>, x: {list}) {{}}");
        refused(&keeps, &["`n` can keep a borrow for `'a` from `x`", "a copy"]);
        refused(&keeps.replace("n: &mut Names<'a>, ", "").replace(") {}", ") -> Names<'a> { loop {} }"), &["its result borrows from `x`"]);
    }
    // What a closure gives is gone when it ends, and a list that Rust changes would get borrows of its own.
    refused_fn("pub fn f(x: impl Fn(&str) -> Vec<&'static str>)", &["`f`", borrow]);
    refused_fn("pub fn f(x: &mut Vec<&str>)", &["`f`", borrow]);
    refused_fn("pub fn f(x: Vec<&mut str>)", &["`f`", borrow]);
    of("Hidden", &["mark it `#[blood::visible]`"]);
    of("(u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)", &["has more than twelve parts"]);
    of("[String; 8193]", &["use a `Vec`"]);
    of("Rc<Obj>", &["is shared by all who hold it", "a copy", "As an object it needs a name"]);
    of("Arc<Obj>", &["is shared by all who hold it"]);
    refused_fn("pub fn f() -> Vec<Arc<std::sync::atomic::AtomicU8>>", &["is shared by all who hold it"]);
    of("Rc<[Obj]>", &["is shared by all who hold it"]);
    let hasher = "pub struct Seeded(u64);
        impl std::hash::BuildHasher for Seeded { type Hasher = std::hash::DefaultHasher; fn build_hasher(&self) -> Self::Hasher { loop {} } }";
    let given = |ty: &str| {
        [
            format!("pub fn f(x: {ty}) {{}}"),
            format!("pub fn f(x: &mut {ty}) {{}}"),
            format!("pub fn f(x: Vec<Option<{ty}>>) {{}}"),
            format!("pub fn f(x: impl Fn() -> {ty}) {{}}"),
            format!("pub fn f(x: impl Fn(&mut {ty})) {{}}"),
            format!("pub fn f(x: Box<dyn Fn() -> {ty} + Send>) {{}}"),
            format!("pub async fn f(x: {ty}) {{}}"),
            format!("pub fn f(x: With) {{}} #[blood::visible] pub struct With {{ pub all: Vec<{ty}> }}"),
        ]
    };
    for ty in ["std::collections::HashMap<u8, u8, Seeded>", "std::collections::HashSet<u8, Seeded>"] {
        for function in given(ty) {
            refused(&format!("{hasher} #[blood::visible] {function}"), &["`f`", "crosses to Blood only", "no `Default`"]);
        }
    }
    refused(
        &format!("{hasher} #[blood::visible] pub fn f<T: std::hash::Hash + Eq>(x: std::collections::HashSet<T, Seeded>) {{}}"),
        &["`f`", "no `Default`"],
    );
    // In a field it is a part of something that has no list in its place.
    for part in ["Option<[u8; 2]>", "(u8, [u8; 2])", "Box<[u8; 2]>"] {
        refused(
            &format!(
                "#[blood::visible] #[derive(PartialEq, Eq, PartialOrd, Ord)] pub struct K {{ pub at: {part} }}
                 #[blood::visible] pub fn f() -> std::collections::BTreeMap<K, u8> {{ loop {{}} }}"
            ),
            &["`K`", "cannot be a key in Blood", "Make the array a field of its own"],
        );
    }
    refused(
        "#[blood::visible] #[derive(PartialEq, Eq, PartialOrd, Ord)] pub struct Obj { v: Vec<u8> }
         #[blood::visible] pub fn f() -> std::collections::BTreeMap<Obj, u8> { loop {} }",
        &["`Obj`", "cannot be a key in Blood"],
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
         #[blood::visible] pub fn f(x: &[(u8, Grows)], y: &G<u8>) {}",
        &["`f`", "`(u8, Grows)`", "cannot be the element of a slice"],
    );
}

#[test]
fn errors_that_have_no_text() {
    let f = "#[blood::visible] pub fn f() -> Result<u8, Silent> { loop {} }";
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
    refused_fn("pub async fn f()", &["`f`"]);
}

/// A symbol has to be ASCII. The error is about the item, not about the wrappers.
#[test]
fn constants_that_cannot_cross() {
    refused("pub struct Hidden; #[blood::visible] pub const C: Hidden = Hidden;", &["`C`", "its type `Hidden`", "blood::visible"]);
    refused("#[blood::visible] pub const C: () = ();", &["`C`", "says nothing"]);
    refused("pub struct Hidden; #[blood::visible] pub static S: Hidden = Hidden;", &["`S`", "Hidden", "blood::visible"]);
    // A type that is visible has all that is public.
    let hidden = "pub struct Hidden; #[blood::visible] pub struct S; impl S { pub const C: Hidden = Hidden; }";
    refused(hidden, &["`S::C`", "its type `Hidden`", "blood::skip"]);
}

#[test]
fn lifetimes_that_cannot_cross() {
    // A text and a slice of numbers can be copied for ever. Nothing else is: of a struct the padding would be read.
    for lent in ["u8", "Obj", "(u8, u8)", "mut [u8]", "[String]", "[P]", "&'static str"] {
        let source = format!("#[blood::visible] #[repr(C)] pub struct P {{ pub a: u8, pub b: u32 }}
            #[blood::visible] pub struct Obj {{ v: Vec<u8> }} #[blood::visible] pub fn f(x: &'static {lent}) {{}}");
        refused(&source, &["`f`", "`x`"]);
    }
    refused_fn(
        "pub fn f<'a, 'b: 'static>(x: &'a str, y: &'b str) -> &'a str",
        &["`'b`", "outlives `'static`"],
    );
    refused_fn("pub fn f<'a>(x: &'a str) where 'a: 'static", &["`'a`", "outlives `'static`"]);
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
         #[blood::visible] pub struct S<'a> { v: std::rc::Rc<Cell<&'a [u8]>> }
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
         impl S { pub fn bytes(&mut self) -> &mut [u8] { &mut self.v } }",
        &["`S::bytes`", "borrows from `self`", "`Copy`", "by value"],
    );
    // A copy of the bytes does not do for what goes on reading them.
    refused(
        "#[blood::visible] #[derive(Clone, Copy)] pub struct S { v: [u8; 4] }
         #[blood::visible] pub struct Bytes<'a> { rest: &'a [u8] }
         impl S { pub fn bytes(&self) -> Bytes<'_> { Bytes { rest: &self.v } } }",
        &["`S::bytes`", "borrows from `self`", "`Copy`", "by value"],
    );
}

#[test]
fn one_owner_of_what_has_one_or_none() {
    let refuse = |source: &str, want: &[&str]| refused(source, want);
    refuse("#[blood::visible(one_owner)] pub struct S { v: Vec<u8> }", &["`S`", "needs no `one_owner`"]);
    refuse("#[blood::visible(one_owner)] #[derive(Clone, Copy)] pub struct S { pub v: u8 }", &["`S`", "cannot have `one_owner`", "by value"]);
    refuse("#[blood::visible(one_owner)] #[derive(Clone)] pub struct S { pub v: Vec<String> }", &["`S`", "cannot have `one_owner`", "by value"]);
    refuse("#[blood::visible(one_owner)] pub fn f() {}", &["`blood::visible`", "on a struct or an enum"]);
    refuse("#[blood::visible(one_owner, one_owner)] #[derive(Clone, Copy)] pub struct S { v: u8 }", &["`blood::visible`", "takes no arguments"]);
}

/// [`refused_fn`] for one on types with a lifetime: `Cut` is `Copy`, `Reader` is not, and `Held` can take
/// something in through `&`, where others that share the cell see it.
fn refused_borrow(function: &str, want: &[&str]) {
    let source = format!(
        "use std::cell::Cell;
         #[blood::visible] pub struct Obj {{ v: Vec<u8> }}
         #[blood::visible] #[derive(Clone, Copy)] pub struct Cut<'a>(&'a str);
         #[blood::visible] pub struct Reader<'a> {{ rest: &'a str }}
         #[blood::visible] pub struct Held<'a>(std::rc::Rc<Cell<&'a str>>);
         #[blood::visible] pub {function}"
    );
    refused(&source, &[&["`f`"], want].concat());
}

/// The lifetimes come from the types, however they are written: here most of them are left out.
#[test]
fn borrowed_types_that_link_two_parameters() {
    // `f` may keep what the second one points to in the first one.
    refused_borrow("fn f<'a>(x: &Held<'a>, y: &'a str) { x.0.set(y) }", &["`x`", "`y`", "`'a`"]);
    refused_borrow("fn f<'a>(x: &mut Held<'a>, y: Cut<'a>) { x.0.set(y.0) }", &["`x`", "`y`", "`'a`"]);
    refused_borrow("fn f<'a>(x: Held<'a>, y: &'a str) { x.0.set(y) }", &["`x`", "`y`", "`'a`"]);
    // Blood has no owner to keep for what nobody in Blood owns.
    refused_borrow("fn f<'a>(x: &mut &'a str, y: &'a str) { *x = y }", &["`f`"]);
    // Such a cell may be anywhere, also where a field does not say so.
    for cell in [
        "&'a Cell<&'a str>",
        "*mut &'a str",
        "std::marker::PhantomData<fn(&'a str)>",
        "std::sync::Arc<std::sync::Mutex<&'a str>>",
    ] {
        refused(
            &format!(
                "use std::cell::Cell; #[blood::visible] pub struct S<'a> {{ t: {cell} }}
                 impl<'a> S<'a> {{ pub fn keep(&self, t: &'a str) {{}} }}"
            ),
            &["`S::keep`", "`self`", "`t`", "skip"],
        );
    }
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
    for result in ["S<'_>", "S", "Option<S<'_>>", "(u8, S<'_>)"] {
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
fn slices_of_borrows() {
    refused_fn("pub fn f(x: &mut [&str])", &["`x`"]);
    refused_fn("pub fn f(x: &[&mut [u8]])", &["&mut [u8]"]);
    refused_fn("pub fn f(x: &[(&str, &mut u8)])", &["`x`"]);
}

/// Rust gets a list of texts that is made for the call, so nothing may stay behind that borrows one of them.
#[test]
fn texts_are_lent_for_the_call() {
    refused_fn("pub fn f<'a>(x: &[&'a str]) -> &'a str", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f<'a>(x: &'a [&str]) -> Option<&'a str>", &["borrows from `x`", "crosses as a copy"]);
    refused_fn("pub fn f(x: &[&'static str])", &["`x`", "`'static`"]);
    refused_fn("pub fn f(x: &mut [&str])", &["&str"]);
    refused_fn("pub fn f<'a>(x: &[&'a str], y: &mut Keeps<'a>)", &["`'a`", "`x`", "`y`"]);
    refused_fn("pub fn f(x: Vec<&'static str>)", &["&"]);
}

#[test]
fn marks_that_mean_nothing() {
    refused("#[blood::visble] pub struct S;", &["blood::visble"]);
    refused("#[blood::visible(all)] pub struct S;", &["blood::visible"]);
    refused("#[blood::visible(data)] pub trait T {}", &["blood::visible", "takes no arguments"]);
    refused("#[blood::visible] pub mod m {}", &["blood::visible", "or on a trait"]);
    refused("#[blood::visible(data)] pub const C: u8 = 0;", &["blood::visible", "takes no arguments"]);
    refused("#[blood::expose(data)] pub use std::f64::consts::PI;", &["blood::expose", "no arguments on a constant"]);
    refused("pub mod m { pub const C: u8 = 0; } #[blood::expose] pub use m::C;", &["`C`", "blood::visible"]);
    refused("#[blood::visible(data)] pub union U { pub a: u8 }", &["`U`", "is a union"]);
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
    refused("#[blood::visible] pub struct S<const N: usize>([u8; N]);", &["`S`", "a constant as a parameter", "pub type"]);
    refused("#[blood::visible] pub struct S<T: Iterator>(T);", &["`S`", "Iterator"]);
    // Every method is asked for, so one that needs more than the type does is an error.
    refused(
        "#[blood::visible] pub struct S<T>(Vec<T>); impl<T: Ord> S<T> { pub fn sort(&mut self) { self.0.sort() } }",
        &["`S::sort`", "`T: Ord`", "Write the bound where `S` is defined"],
    );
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
    refused_fn("pub fn f(x: &Obj) -> &(&str, Vec<String>)", &["(&str, Vec<String>)", "stays in Rust"]);
    refused_fn("pub fn f(x: Vec<(u8, &Obj)>)", &["`x`", "borrow"]);
    refused_fn("pub fn f(x: &str) -> (&str, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)", &["has more than twelve parts"]);
    refused_fn("pub fn f(x: &str) -> (&str, Hidden)", &["it holds a `Hidden`", "blood::visible"]);
    refused_fn("pub fn f(x: (&str, (&str, u8)))", &["`x`", "holds an object, a borrow or a value of a type parameter"]);
    refused_fn("pub fn f(x: (&'static [String], u8))", &["`x`", "'static"]);
    refused_fn(
        "pub fn f(x: Option<(&str, Obj)>)",
        &["`x`", "holds an object, a borrow or a value of a type parameter"],
    );
    refused_fn("pub fn f(x: &mut (u8, &str))", &["`x`"]);
    refused_fn("pub fn f(x: &mut [(u8, Obj)])", &["(u8, Obj)", "element of a slice"]);
    refused_fn("pub fn f(x: &mut [(u8, &str)])", &["(u8, &str)", "element of a slice"]);
    refused_fn("pub fn f(x: &mut [char]) -> &mut char", &["borrows from `x`", "crosses as a copy"]);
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
    refused("#[blood::expose] pub use std::iter::zip;", &["`std::iter::zip`", "`A: IntoIterator`"]);
    refused("#[blood::visible] pub fn end(_: impl std::io::Read + std::io::Seek) {}", &["`end`", "Read`"]);
    refused("#[blood::expose(data)] pub use std::thread::yield_now;", &["`yield_now`", "only a type"]);
    refused("#[blood::expose] pub use std::fmt::Display;", &["`Display` cannot be a trait in Blood", "`Formatter<'_>`"]);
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
        #[lang = "future_trait"] pub trait Future {}
        #[lang = "global_alloc_ty"] pub struct Global;
        #[rustc_diagnostic_item = "Vec"] pub struct Vec<T, A = Global> { p: *const T, a: A }
        #[blood::visible] pub struct R { pub sizes: Vec<usize>, pub offsets: Vec<isize> }
        #[blood::visible] pub fn f(x: &mut R) -> &mut [R] { loop {} }
    "#;
    for target in ["x86_64-unknown-linux-gnu", "i686-unknown-linux-gnu", "wasm32-unknown-unknown"] {
        refused_with(&["--target", target], source, &["`f`", "`&mut [R]`", "offer a function"]);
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
fn an_ordering_that_is_exposed() {
    refused(
        "#[blood::expose] pub use std::cmp::Ordering;",
        &["`Ordering` needs no mark: Blood has this type"],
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

/// Rust gets a path that is made for the call, and Blood a copy of one: nothing can go on borrowing from either.
#[test]
fn what_borrows_from_a_text_of_the_system() {
    let parts = "#[blood::visible] pub struct Parts<'a>(std::path::Components<'a>);";
    for given in ["p: &'a std::path::Path", "p: Option<&'a std::path::Path>"] {
        let source = format!("{parts} #[blood::visible] pub fn f<'a>({given}) -> Parts<'a> {{ loop {{}} }}");
        refused(&source, &["`f`", "borrows from `p`, which crosses as a copy"]);
    }
    refused_fn("pub fn f(p: &std::path::Path) -> Option<&str>", &["borrows from `p`, which crosses as a copy"]);
    refused_fn("pub fn f<'a>(p: &'a [std::io::IoSlice<'a>]) -> &'a [u8]", &["borrows from `p`, which crosses as a copy"]);
    refused_fn("pub fn f(p: &'static std::path::Path)", &["`p`", "'static"]);
    refused_fn("pub fn f(p: Option<&'static std::ffi::CStr>)", &["`p`", "'static"]);
    refused_fn("pub fn f(p: &[std::io::IoSlice<'static>])", &["`p`", "'static"]);
    refused_fn("pub fn f(p: &mut std::path::Path)", &["`p`"]);
    for kept in ["p: &'a std::path::Path", "p: Option<&'a std::ffi::CStr>", "p: &[std::io::IoSlice<'a>]", "p: &[&'a str]"] {
        let object = "#[blood::visible] pub struct Keeper<'a>(Vec<&'a [u8]>);";
        refused_fn(&format!("pub fn f<'a>(k: &mut Keeper<'a>, {kept}) {{ loop {{}} }} {object} fn g()"), &["`k` can keep a borrow", "from `p`"]);
    }
}
