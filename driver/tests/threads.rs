//! Which types may cross to another thread, and which may be read from several: what rustc says, for every lifetime.

mod common;

use common::json::Json;
use common::*;

/// `(name, Send, Sync)` for each type of the crate that is not plain data.
fn threads_of(source: &str) -> Vec<(String, bool, bool)> {
    let dir = fresh_dir("threads");
    let out = compile(&dir, "good", &[], source);
    assert!(out.status.success(), "{}", stderr(&out));
    let view = Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap());
    let flag = |t: &Json, key: &str| match &t[key] {
        Json::Bool(flag) => *flag,
        other => panic!("`{key}` is {other:?}"),
    };
    view["types"].list().iter().map(|t| (t["name"].str().into(), flag(t, "send"), flag(t, "sync"))).collect()
}

#[test]
fn types_say_what_threads_may_do() {
    let types = threads_of(
        "use std::{cell::{Cell, RefCell}, marker::PhantomData, rc::Rc, sync::{Mutex, MutexGuard}};
         #[blood::visible] pub struct Both { v: Vec<u8> }
         #[blood::visible] pub struct Locked { v: Mutex<Cell<u8>> }
         #[blood::visible] pub struct Counts { n: Cell<u64> }
         #[blood::visible] pub struct Borrows { n: RefCell<Vec<u8>> }
         #[blood::visible] pub struct Shares { n: Rc<u8> }
         #[blood::visible] pub struct Deep { n: Vec<Option<Box<(u8, Rc<u8>)>>> }
         #[blood::visible] pub struct Address { n: *const u8 }
         #[blood::visible] pub struct Anything { n: Box<dyn Fn() -> u8> }
         #[blood::visible] pub struct Sendable { n: Box<dyn Fn() -> u8 + Send> }
         #[blood::visible] pub struct Guard<'a> { n: MutexGuard<'a, u8> }
         #[blood::visible] pub struct Promised { n: *const u8 }
         unsafe impl Send for Promised {}
         unsafe impl Sync for Promised {}
         #[blood::visible] #[derive(Clone, Copy)] pub struct Id { n: u32 }
         #[blood::visible] #[derive(Clone, Copy)] pub struct Local { n: u32, p: PhantomData<*const u8> }",
    );
    let want = [
        ("Both", true, true),
        ("Locked", true, true),
        ("Counts", true, false),
        ("Borrows", true, false),
        ("Shares", false, false),
        ("Deep", false, false),
        ("Address", false, false),
        ("Anything", false, false),
        ("Sendable", true, false),
        ("Guard", false, true),
        ("Promised", true, true),
        ("Id", true, true),
        ("Local", false, false),
    ];
    assert_eq!(types, want.map(|(name, send, sync)| (name.to_string(), send, sync)));
}

/// A promise for `'static` only is none: Blood has values with any lifetime.
#[test]
fn a_promise_for_static_only_is_none() {
    let types = threads_of(
        "use std::marker::PhantomData;
         #[blood::visible] pub struct Some<'a> { n: &'a str, p: PhantomData<*const u8> }
         unsafe impl Send for Some<'static> {}
         unsafe impl Sync for Some<'static> {}
         #[blood::visible] pub struct All<'a> { n: &'a str, p: PhantomData<*const u8> }
         unsafe impl Send for All<'_> {}
         unsafe impl Sync for All<'_> {}
         #[blood::visible] pub struct Reads<'a> { n: &'a std::cell::Cell<u8> }",
    );
    let want = [("Some", false, false), ("All", true, true), ("Reads", false, false)];
    assert_eq!(types, want.map(|(name, send, sync)| (name.to_string(), send, sync)));
}
