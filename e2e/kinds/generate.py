#!/usr/bin/env python3
"""Kinds of value in kinds of value, in every place where one crosses: a crate and a Blood test for all combinations.

Each function of the crate takes or gives one type in one place. Every leaf of a value has a number of its own, so a
value that arrives twice, or in the place of another, shows. Both sides write down what they have, and the test compares.

`run.py` runs them, and writes the suite `kinds` and its crate: a choice that runs in seconds.
"""

import functools
import os
import re

# ---- types: tuples with the name of the kind first

LEAVES = [
    "u64", "bool", "char", "f64", "unit", "Ordering", "Duration",
    "String", "VecU64", "VecString", "ArcNums", "Keyed", "Plain", "Owned", "Enum", "Copied", "Tag", "Obj",
    "NonZero", "Range", "U128", "Ip", "Whole", "OsPath", "PathCow",
    "T", "VecT", "MapT", "Shelf", "Roll", "Steps", "Call",
]
# What has no name in Rust: only a function gives one.
NAMELESS = ["Steps", "Call"]
BORROWS = ["str", "SliceU64", "Spans", "RefT", "SliceT", "Strip", "RefObj", "MutT", "MutObj", "MutsT", "MutsU64"]

RUST = {
    "NonZero": "std::num::NonZero<u32>", "Range": "std::ops::Range<u64>", "U128": "u128", "Ip": "std::net::IpAddr", "Whole": "std::ops::RangeInclusive<u64>", "OsPath": "std::path::PathBuf", "PathCow": "std::borrow::Cow<'static, std::path::Path>",
    "u64": "u64", "bool": "bool", "char": "char", "f64": "f64", "unit": "()", "Ordering": "std::cmp::Ordering",
    "Duration": "std::time::Duration", "String": "String", "VecU64": "Vec<u64>", "VecString": "Vec<String>", "ArcNums": "std::sync::Arc<Vec<u64>>", "Keyed": "std::collections::BTreeMap<[u8; 2], u64>",
    "Plain": "Plain", "Owned": "Owned", "Enum": "Enum", "Copied": "Copied", "Tag": "Tag<T>", "Obj": "Obj", "T": "T", "VecT": "Vec<T>", "MapT": "std::collections::BTreeMap<u64, T>", "Shelf": "Shelf<T>", "Roll": "Box<Row<T>>",
    "Steps": "impl Iterator<Item = u64>", "Call": "impl Fn(u64) -> u64",
    "str": "&'a str", "SliceU64": "&'a [u64]", "Spans": "&'a [std::ops::Range<u64>]", "RefT": "&'a T", "SliceT": "&'a [T]", "Strip": "&'a Row<T>", "RefObj": "&'a Obj",
    "MutT": "&'a mut T", "MutObj": "&'a mut Obj", "MutsT": "&'a mut [T]", "MutsU64": "&'a mut [u64]",
}
BLOOD = {
    "NonZero": "u32", "Range": "(u64, u64)", "U128": "std.U128", "Ip": "std.sys.IpAddr", "Whole": "(u64, u64)", "OsPath": "std.path.OsPath", "PathCow": "std.path.OsPath",
    "u64": "u64", "bool": "bool", "char": "std.text.Char", "f64": "f64", "unit": "()", "Ordering": "std.Ordering",
    "Duration": "std.time.Duration", "String": "str", "VecU64": "Vec<u64>", "VecString": "Vec<str>", "ArcNums": "Vec<u64>", "Keyed": "std.BTreeMap<Vec<u8>, u64>",
    "Plain": "kinds.Plain", "Owned": "kinds.Owned", "Enum": "kinds.Enum", "Copied": "kinds.Copied", "Tag": "kinds.Tag<{T}>", "Obj": "kinds.Obj",
    "T": "{T}", "VecT": "Vec<{T}>", "MapT": "Vec<(u64, {T})>", "Shelf": "kinds.Shelf<{T}>", "Roll": "kinds.Roll<{T}>",
    "Steps": "kinds.Rust.GivenSteps", "Call": "kinds.Rust.GivenAdding",
    "str": "view str", "SliceU64": "[u64]", "Spans": "Vec<(u64, u64)>", "RefT": "view {T}", "SliceT": "kinds.Rust.Values<{T}>", "Strip": "kinds.Strip<{T}>", "RefObj": "kinds.Obj.Ref",
    "MutT": "kinds.Rust.Place<{T}>", "MutObj": "kinds.Obj.Mut", "MutsT": "kinds.Rust.Places<{T}>", "MutsU64": "kinds.Rust.Places<u64>",
}

def is_leaf(x): return len(x) == 1

def name(x):
    if is_leaf(x): return x[0]
    return "_".join([x[0]] + [name(part) for part in x[1:]])

def leaves(x): return {x[0]} if is_leaf(x) else set().union(*(leaves(part) for part in x[1:]))

def kinds(x): return {x[0]} if is_leaf(x) else {x[0]}.union(*(kinds(part) for part in x[1:]))

def rust(x, lifetime="'a"):
    if is_leaf(x): return RUST[x[0]].replace("'a ", lifetime + " " if lifetime else "")
    parts = [rust(part, lifetime) for part in x[1:]]
    return {
        "opt": "Option<{0}>", "pair": "({0}, {1})", "arr": "[{0}; 2]", "vec": "Vec<{0}>", "box": "Box<{0}>",
        "bnd": "std::ops::Bound<{0}>",
        "res": "Result<{0}, {1}>",
    }[x[0]].format(*parts)

def is_apart(x):
    """An array of what is no data: for Blood a tuple, and an argument for each element."""
    return x[0] == "arr" and has(settled(x), "Copied", "Tag", "Obj", "Shelf", "Roll", *NAMELESS, *BORROWS)

def is_itself(x):
    """A box of an object: Blood has each one in a box anyway, and the bytes of one that is copied. One of a value of a type
    parameter crosses without the box, too."""
    return x[0] == "box" and has(x[1], "T", "VecT", "MapT", "Shelf", "Roll") or x in (("box", ("Obj",)), ("box", ("Copied",)), ("box", ("Tag",)))

# What is no plain data, and what crosses next to a value of a type parameter only as an argument of its own.
NO_WORDS = ["ArcNums", "Copied", "Keyed", "Obj", "OsPath", "PathCow", "Roll", "Shelf", "Tag"]

def is_split(x):
    """A tuple of which each part is an argument, though none is a borrow."""
    if x[0] != "pair" or not all(map(is_leaf, x[1:])): return False
    parts = [part[0] for part in x[1:]]
    return any(part in ("T", "VecT", "MapT") for part in parts) and any(part in NO_WORDS for part in parts)

# What Blood has of a borrow once it owns it. The first five are those of which a list is one of copies.
OWNED = {
    "str": ("String",), "SliceU64": ("VecU64",), "Spans": ("vec", ("Range",)), "RefT": ("T",), "SliceT": ("VecT",),
    "Strip": ("Roll",), "RefObj": ("Obj",), "MutObj": ("Obj",), "MutT": ("T",), "MutsT": ("VecT",), "MutsU64": ("VecU64",),
}
COPIED = list(OWNED)[:5]

def owned(x, *only):
    """The same that owns all it has, or all but what is not in `only`."""
    if is_leaf(x): return OWNED[x[0]] if x[0] in (only or OWNED) else x
    return (x[0], *(owned(part, *only) for part in x[1:]))

def seen(x):
    """What Blood gets: a list of borrows is one of copies."""
    return owned(x, *COPIED) if x[0] == "vec" else x

def settled(x):
    """The same with each list of borrows in it as one of copies."""
    x = seen(x)
    return x if is_leaf(x) else (x[0], *map(settled, x[1:]))

def copies_t(x): return not is_leaf(x) and (x[0] == "vec" and has(x, "RefT", "SliceT") or any(copies_t(part) for part in x[1:]))

def blood(x, t):
    x = seen(x)
    if is_itself(x): return blood(x[1], t)
    if is_leaf(x): return BLOOD[x[0]].replace("{T}", t)
    if is_apart(x): return blood(("pair", x[1], x[1]), t)
    parts = [blood(part, t) for part in x[1:]]
    return {
        "opt": "std.Option<{0}>", "pair": "({0}, {1})", "arr": "[{0}; 2]", "vec": "Vec<{0}>", "box": "std.Box<{0}>",
        "bnd": "std.Bound<{0}>",
        "res": "std.Result<{0}, {1}>",
    }[x[0]].format(*parts)

def has(x, *kinds): return bool(leaves(x) & set(kinds))
def has_t(x): return has(x, "T", "Tag", "VecT", "MapT", "Shelf", "Roll", "RefT", "SliceT", "Strip", "MutT", "MutsT")
def borrows(x): return has(x, *BORROWS)
def is_linear(x): return has(x, "Obj", "T", "VecT", "MapT", "Shelf", "Roll", "MutT", "MutObj", "MutsT", "MutsU64", *NAMELESS)

def values(x):
    """How many values of a type parameter there are, at most."""
    if is_leaf(x): return {"T": 1, "RefT": 1, "MutT": 1, "VecT": 2, "MapT": 2, "Shelf": 2, "Roll": 2, "SliceT": 2, "Strip": 2, "MutsT": 2}.get(x[0], 0)
    return sum(values(part) for part in x[1:]) * (2 if x[0] in ("arr", "vec") else 1)

# ---- the types that Blood puts in for `T`: how one is made of a number, and shown

class Inst:
    def __init__(self, key, type, make, show, copies=True):
        self.key, self.type, self.make, self.show, self.copies = key, type, make, show, copies

INSTS = [
    Inst("text", "str", "long(n)", '"$x"'),
    Inst("large", "Large", "Large { id: n, name: long(n), parts: [n; 9] }", '"${x.id} ${x.name} ${x.parts[8]}"'),
    Inst("number", "u64", "n", '"$x"'),
    Inst("odd", "Odd", "Odd { a: n.to_u32(), b: 1, c: n.to_u32() + 1 }", '"${x.a} ${x.b} ${x.c}"'),
    Inst("wide", "Wide", "Wide { id: n, name: long(n) }", '"${x.id} ${x.name}"'),
    Inst("pair", "(Option<str>, u8)", "(Option<str>.Some(long(n)), n.to_u8())", '"${x.0 ?? "none"} ${x.1}"'),
    Inst("object", "kinds.Obj", "kinds.Obj.new(n)", "x.name()", copies=False),
]

# ---- Rust

RUST_HEAD = """//! Made by `e2e/kinds/generate.py`: one function for each kind of value in each place.
#![allow(clippy::all, warnings)]

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

#[blood::visible]
#[derive(Clone, Debug, PartialEq)]
pub struct Obj(String);

/// The type of a borrow comes from a function of Rust's.
#[blood::visible]
pub fn lent(x: &Obj) -> &Obj { x }
impl Obj {
    pub fn new(n: u64) -> Obj { Obj(long(n)) }
    pub fn name(&self) -> String { self.0.clone() }
}

/// The first that give such a type, which is called after them.
#[blood::visible]
pub fn steps(n: u64) -> impl Iterator<Item = u64> { n..n + 3 }
#[blood::visible]
pub fn adding(n: u64) -> impl Fn(u64) -> u64 { move |x| x + n }
/// The tests name `Values`, also where no case gives any.
#[blood::visible]
pub fn all_of<T>(all: &[T]) -> &[T] { all }

/// Its fields are its own, and it is `Copy`.
#[blood::visible]
#[derive(Clone, Copy)]
pub struct Copied { a: u64, b: u8 }

impl Copied {
    pub fn new(n: u64) -> Copied { Copied { a: n, b: 7 } }
    pub fn number(&self) -> u64 { self.a * 10 + self.b as u64 }
}

/// The same for one type of value, of which it holds none.
pub struct TagOf<T>(u64, std::marker::PhantomData<fn() -> T>);
impl<T> Clone for TagOf<T> { fn clone(&self) -> Self { *self } }
impl<T> Copy for TagOf<T> {}
#[blood::expose]
pub type Tag<T> = TagOf<T>;

impl<T> TagOf<T> {
    pub fn new(n: u64) -> TagOf<T> { TagOf(n, std::marker::PhantomData) }
    pub fn number(&self) -> u64 { self.0 * 10 + 3 }
}

#[blood::visible]
#[derive(Clone, Copy, PartialEq)]
pub struct Plain { pub a: u8, pub b: (bool, u64) }

#[blood::visible]
#[derive(Clone, PartialEq)]
pub struct Owned { pub name: String, pub n: u64 }

#[blood::visible]
#[derive(Clone, PartialEq)]
pub enum Enum { Empty, Number(u64), Text { text: String } }

/// An object that holds values of Blood's.
pub struct Rack<T>(Vec<T>);

#[blood::expose]
pub type Shelf<T> = Rack<T>;

impl<T> Rack<T> {
    pub fn new() -> Self { Rack(Vec::new()) }
    pub fn push(&mut self, value: T) { self.0.push(value) }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn at(&self, i: usize) -> Option<&T> { self.0.get(i) }
}

/// What has no size of its own. Blood has a borrow of it, or its box.
#[repr(transparent)]
pub struct Row<T>([T]);

#[blood::expose]
pub type Strip<'a, T> = &'a Row<T>;
#[blood::expose]
pub type Roll<T> = Box<Row<T>>;

impl<T> Row<T> {
    pub fn len(&self) -> usize { self.0.len() }
    pub fn at(&self, i: usize) -> Option<&T> { self.0.get(i) }
}

#[blood::visible]
pub fn rolled<T>(values: Vec<T>) -> Box<Row<T>> { unsafe { Box::from_raw(Box::into_raw(values.into_boxed_slice()) as *mut Row<T>) } }
#[blood::visible]
pub fn unrolled<T>(roll: &Box<Row<T>>) -> &Row<T> { roll }
fn row<T>(all: &[T]) -> &Row<T> { unsafe { &*(all as *const [T] as *const Row<T>) } }

struct Thread(std::thread::Thread);
impl Wake for Thread { fn wake(self: Arc<Self>) { self.0.unpark() } }

#[blood::block_on]
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let waker = Waker::from(Arc::new(Thread(std::thread::current())));
    loop {
        match future.as_mut().poll(&mut Context::from_waker(&waker)) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

#[blood::spawn]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) { std::thread::spawn(|| block_on(future)); }

/// Gives way once, so that a future has a state to keep.
async fn turn() {
    let mut done = false;
    std::future::poll_fn(move |c| if done { Poll::Ready(()) } else { done = true; c.waker().wake_by_ref(); Poll::Pending }).await
}

fn long(n: u64) -> String { format!("text number {n} that has a buffer of its own") }

/// What nobody frees, so that a value may borrow it for as long as it likes. It is written down, or it would count as lost.
fn keep<X: ?Sized>(x: &'static mut X) -> &'static mut X {
    static ALL: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
    ALL.lock().unwrap().push(std::ptr::from_mut(x).cast::<u8>() as usize);
    x
}

/// Where the leaves of a value come from.
struct Src<'a, T> { n: u64, k: u64, t: usize, pattern: u64, values: Vec<Option<T>>, lent: &'a [T], changed: &'a mut [T], gone: usize }

impl<'a, T> Src<'a, T> {
    fn new(seed: u64, pattern: u64) -> Self { Src { n: seed, k: 0, t: 0, pattern, values: vec![], lent: &[], changed: &mut [], gone: 0 } }
    fn next(&mut self) -> u64 { self.n += 1; self.n }
    fn some(&mut self) -> bool { self.k += 1; match self.pattern { 0 => true, 1 => false, _ => self.k % 2 == 1 } }
    fn count(&mut self) -> usize { match self.pattern { 0 => 2, 1 => 0, _ => 1 } }
    fn value(&mut self) -> T { self.t += 1; self.values[self.t - 1].take().unwrap() }
    fn lent(&mut self) -> &'a T { self.t += 1; &self.lent[self.t - 1] }
    fn lent_all(&mut self) -> &'a [T] { let count = self.count(); self.t += count; &self.lent[self.t - count..self.t] }
    /// The `gone` values in front of `changed` are taken. Each number is for one value, so those that `value` gave are left out.
    fn changed_all(&mut self, count: usize) -> &'a mut [T] {
        let from = self.t - self.gone;
        let (all, rest) = std::mem::take(&mut self.changed).split_at_mut(from + count);
        self.changed = rest; self.t += count; self.gone = self.t;
        &mut all[from..]
    }
    fn changed(&mut self) -> &'a mut T { &mut self.changed_all(1)[0] }
}

/// What one side has seen. A value of a type parameter is a `T` in the text.
struct Out<T> { text: String, values: Vec<T> }

impl<T> Out<T> {
    fn new() -> Self { Out { text: String::new(), values: vec![] } }
    fn say(&mut self, what: impl std::fmt::Display) { self.text += &format!("{what};"); }
}

"""

R_MAKE = {
    "NonZero": "std::num::NonZero::new(s.next() as u32).unwrap()", "Range": "{ let a = s.next(); a..s.next() }",
    "U128": "{ let a = s.next(); u128::from(a) << 64 | u128::from(s.next()) }",
    "Ip": "{ let n = s.next(); if n % 2 == 0 { std::net::Ipv4Addr::from(n as u32).into() } else { std::net::Ipv6Addr::from(u128::from(n) << 64 | 1).into() } }",
    "Whole": "{ let a = s.next(); a..=s.next() }", "OsPath": "long(s.next()).into()", "PathCow": "std::path::PathBuf::from(long(s.next())).into()",
    "u64": "s.next()", "bool": "s.next() % 2 == 0", "char": "char::from_u32(960 + s.next() as u32 % 100).unwrap()",
    "f64": "s.next() as f64 + 0.5", "unit": "()",
    "Ordering": "[std::cmp::Ordering::Less, std::cmp::Ordering::Equal, std::cmp::Ordering::Greater][s.next() as usize % 3]",
    "Duration": "std::time::Duration::from_nanos(s.next())", "String": "long(s.next())",
    "VecU64": "(0..s.count()).map(|_| s.next()).collect()", "VecString": "(0..s.count()).map(|_| long(s.next())).collect()",
    "Keyed": "(0..s.count()).map(|_| { let n = s.next(); ([(n >> 8) as u8, n as u8], n) }).collect()",
    "ArcNums": "std::sync::Arc::new((0..s.count()).map(|_| s.next()).collect())",
    "Plain": "Plain { a: s.next() as u8, b: (s.next() % 2 == 0, s.next()) }", "Owned": "Owned { name: long(s.next()), n: s.next() }",
    "Enum": "{ let n = s.next(); match n % 3 { 0 => Enum::Empty, 1 => Enum::Number(n), _ => Enum::Text { text: long(n) } } }",
    "Copied": "Copied::new(s.next())", "Tag": "Tag::new(s.next())", "Obj": "Obj::new(s.next())", "Steps": "steps(s.next())", "Call": "adding(s.next())", "T": "s.value()", "VecT": "(0..s.count()).map(|_| s.value()).collect()", "MapT": "(0..s.count()).map(|_| (s.next(), s.value())).collect()",
    "Shelf": "Rack((0..s.count()).map(|_| s.value()).collect())", "Roll": "rolled((0..s.count()).map(|_| s.value()).collect())",
    "str": "keep(String::leak(long(s.next())))", "SliceU64": "{ let all: Vec<u64> = (0..s.count()).map(|_| s.next()).collect(); keep(Vec::leak(all)) }",
    "Spans": "{ let all: Vec<_> = (0..s.count()).map(|_| { let a = s.next(); a..s.next() }).collect(); keep(Vec::leak(all)) }",
    "RefT": "s.lent()", "SliceT": "s.lent_all()", "Strip": "row(s.lent_all())", "RefObj": "keep(Box::leak(Box::new(Obj::new(s.next()))))",
    "MutT": "s.changed()", "MutObj": "keep(Box::leak(Box::new(Obj::new(s.next()))))",
    "MutsT": "{ let count = s.count(); s.changed_all(count) }", "MutsU64": "{ let all: Vec<u64> = (0..s.count()).map(|_| s.next()).collect(); keep(Vec::leak(all)) }",
}
R_SHOW = {
    "NonZero": "o.say(x);", "Range": "o.say(x.start); o.say(x.end);", "U128": "o.say(x);", "Ip": "o.say(x);", "Whole": "o.say(x.start()); o.say(x.end());", "OsPath": "o.say(x.display());", "PathCow": "o.say(x.display());",
    "u64": "o.say(x);", "bool": "o.say(x);", "char": "o.say(x as u32);", "f64": "o.say(x.to_bits());", "unit": 'o.say("unit");',
    "Ordering": "o.say(x as i8 + 1);", "Duration": "o.say(x.as_nanos());", "String": "o.say(x);",
    "VecU64": "o.say(x.len()); for y in x { o.say(y); }", "VecString": "o.say(x.len()); for y in x { o.say(y); }",
    "Keyed": "o.say(x.len()); for (k, y) in x { o.say(k[0]); o.say(k[1]); o.say(y); }",
    "ArcNums": "o.say(x.len()); for y in x.iter() { o.say(y); }",
    "Plain": "o.say(x.a); o.say(x.b.0); o.say(x.b.1);", "Owned": "o.say(x.name); o.say(x.n);",
    "Enum": 'match x { Enum::Empty => o.say("empty"), Enum::Number(n) => o.say(n), Enum::Text { text } => o.say(text) }',
    "Copied": "o.say(x.number());", "Tag": "o.say(x.number());", "Obj": "o.say(x.name());", "Steps": "for y in x { o.say(y); }", "Call": "o.say(x(1));", "T": 'o.say("T"); o.values.push(x);',
    "VecT": 'o.say(x.len()); for y in x { o.say("T"); o.values.push(y); }',
    "MapT": 'o.say(x.len()); for (k, y) in x { o.say(k); o.say("T"); o.values.push(y); }',
    "Shelf": 'o.say(x.0.len()); for y in x.0 { o.say("T"); o.values.push(y); }',
    "Roll": 'o.say(x.0.len()); for y in unsafe { Box::from_raw(Box::into_raw(x) as *mut [T]) }.into_vec() { o.say("T"); o.values.push(y); }',
    "Strip": 'o.say(x.0.len()); for y in &x.0 { o.say("T"); o.values.push(y.clone()); }',
    "str": "o.say(x);", "SliceU64": "o.say(x.len()); for y in x { o.say(y); }", "Spans": "o.say(x.len()); for y in x { o.say(y.start); o.say(y.end); }", "RefT": 'o.say("T"); o.values.push(x.clone());',
    "SliceT": 'o.say(x.len()); for y in x { o.say("T"); o.values.push(y.clone()); }', "RefObj": "o.say(x.name());",
}

def r_make(x):
    if is_leaf(x): return R_MAKE[x[0]]
    parts = [f"mk_{name(part)}(s)" for part in x[1:]]
    return {
        "opt": "if s.some() {{ Some({0}) }} else {{ None }}", "pair": "({0}, {1})", "arr": "[{0}, {0}]",
        "vec": "(0..s.count()).map(|_| {0}).collect()", "box": "Box::new({0})", "res": "if s.some() {{ Ok({0}) }} else {{ Err({1}) }}",
        "bnd": "if !s.some() {{ std::ops::Bound::Unbounded }} else if s.k % 4 < 2 {{ std::ops::Bound::Included({0}) }} else {{ std::ops::Bound::Excluded({0}) }}",
    }[x[0]].format(*parts)

def r_show(x):
    if is_leaf(x): return R_SHOW[x[0]]
    show = [f"sh_{name(part)}" for part in x[1:]]
    return {
        "opt": 'match x {{ Some(y) => {{ o.say("some"); {0}(y, o) }} None => o.say("none") }}', "pair": "{0}(x.0, o); {1}(x.1, o);",
        "arr": "for y in x {{ {0}(y, o) }}", "vec": "o.say(x.len()); for y in x {{ {0}(y, o) }}", "box": "{0}(*x, o);",
        "bnd": 'match x {{ std::ops::Bound::Included(y) => {{ o.say("from"); {0}(y, o) }} std::ops::Bound::Excluded(y) => {{ o.say("after"); {0}(y, o) }} std::ops::Bound::Unbounded => o.say("all") }}',
        "res": 'match x {{ Ok(y) => {{ o.say("ok"); {0}(y, o) }} Err(y) => {{ o.say("err"); {1}(y, o) }} }}',
    }[x[0]].format(*show)

# ---- Blood

BLOOD_HEAD = """/// Made by `e2e/kinds/generate.py`: what crosses in each place, against what was sent.
namespace kindsapp

@derive(Eq)
priv struct Large { priv id: u64, priv name: str, priv parts: [u64; 9] }
@derive(Eq, Copy)
priv struct Odd { priv a: u32, priv b: u32, priv c: u32 }
@align(32) @derive(Eq)
priv struct Wide { priv id: u64, priv name: str }

priv fn long(n: u64) -> str { "text number $n that has a buffer of its own" }

/// Where the leaves of a value come from, as in Rust.
priv struct Src { priv n: u64, priv k: u64 = 0, priv t: u64 = 500, priv pattern: u64 }

priv fn src(n: u64, pattern: u64) -> Src { Src { n, pattern } }
priv fn Src.next(mut s: Src) -> u64 { s.n += 1; s.n }
priv fn Src.value(mut s: Src) -> u64 { s.t += 1; s.t - 1 }
priv fn Src.some(mut s: Src) -> bool { s.k += 1; if s.pattern == 0 { true } else if s.pattern == 1 { false } else { s.k % 2 == 1 } }
priv fn Src.count(s: Src) -> u64 { if s.pattern == 0 { 2 } else if s.pattern == 1 { 0 } else { 1 } }

priv struct Out { priv text: str = "", priv values: Vec<str> = [] }
priv fn Out.say(mut o: Out, what: str) { o.text.push(what); o.text.push(";") }
priv fn Out.value(mut o: Out, what: str) { o.say("T"); o.values.push(what.clone()) }
priv fn Out.all(o: Out) -> str { "${o.text}|${std.text.join(o.values, ",")}" }
"""

B_MAKE = {
    "NonZero": "s.next().to_u32()", "Range": "{ let a = s.next(); (a, s.next()) }",
    "U128": "{ let a = s.next(); std.U128 { hi: a, lo: s.next() } }",
    "Ip": "{ let n = s.next(); if n % 2 == 0 { std.sys.IpAddr.V4(std.sys.Ipv4Addr { addr: n.to_u32() }) } else { std.sys.IpAddr.V6(std.sys.Ipv6Addr { hi: n, lo: 1 }) } }",
    "Whole": "{ let a = s.next(); (a, s.next()) }", "OsPath": "std.path.OsPath.from_str(long(s.next()))", "PathCow": "std.path.OsPath.from_str(long(s.next()))",
    "u64": "s.next()", "bool": "s.next() % 2 == 0", "char": "std.text.Char(960 + s.next().to_u32() % 100)", "f64": "s.next().to_f64() + 0.5",
    "unit": "()", "Ordering": "{ let n = s.next() % 3; if n == 0 { .Less } else if n == 1 { .Equal } else { .Greater } }",
    "Duration": "std.time.Duration { ns: s.next().to_i64() }", "String": "long(s.next())",
    "VecU64": "[s.next() for _ in 0..s.count()]", "VecString": "[long(s.next()) for _ in 0..s.count()]",
    "Keyed": "{ let m: std.BTreeMap<Vec<u8>, u64> = std.BTreeMap.new(); for _ in 0..s.count() { let n = s.next(); let _ = m.insert([(n >> 8 & 255).to_u8(), (n & 255).to_u8()], n) }; m }",
    "ArcNums": "[s.next() for _ in 0..s.count()]",
    "Plain": "{ let a = s.next(); let b = s.next(); kinds.Plain { a: a.to_u8(), b: (b % 2 == 0, s.next()) } }",
    "Owned": "{ let a = s.next(); kinds.Owned { name: long(a), n: s.next() } }",
    "Enum": "{ let n = s.next(); if n % 3 == 0 { .Empty } else if n % 3 == 1 { .Number(n) } else { .Text { text: long(n) } } }",
    "Copied": "kinds.Copied.new(s.next())", "Tag": "kinds.Tag.new<{T}>(s.next())", "Obj": "kinds.Obj.new(s.next())", "Steps": "kinds.steps(s.next())", "Call": "kinds.adding(s.next())", "T": "el_{I}(s.value())",
    "VecT": "{ let v = Vec.new_linear<{T}>(); for _ in 0..s.count() { v.push_linear(move el_{I}(s.value())) }; v }",
    "MapT": "{ let v = Vec.new_linear<(u64, {T})>(); for _ in 0..s.count() { let k = s.next(); v.push_linear((k, move el_{I}(s.value()))) }; v }",
    "Roll": "{ let v = Vec.new_linear<{T}>(); for _ in 0..s.count() { v.push_linear(move el_{I}(s.value())) }; kinds.rolled<{T}>(move v) }",
    "Shelf": "{ let v = kinds.Shelf.new<{T}>(); for _ in 0..s.count() { v.push(el_{I}(s.value())) }; v }",
}
B_SHOW = {
    "NonZero": 'o.say("$x")', "Range": 'o.say("${x.0}"); o.say("${x.1}")', "U128": 'o.say("$x")', "Ip": 'o.say("$x")', "Whole": 'o.say("${x.0}"); o.say("${x.1}")', "OsPath": 'o.say("$x")', "PathCow": 'o.say("$x")',
    "u64": 'o.say("$x")', "bool": 'o.say("$x")', "char": 'let c: u32 = x; o.say("$c")', "f64": 'o.say("${x.to_bits()}")', "unit": 'let _ = x; o.say("unit")',
    "Ordering": 'o.say(match x { .Less => "0", .Equal => "1", .Greater => "2" })', "Duration": 'o.say("${x.ns}")', "String": "o.say(x)",
    "VecU64": 'o.say("${x.len()}"); for y in x { o.say("$y") }', "Keyed": 'o.say("${x.len()}"); x.for_each({ k, y => o.say("${k[0]}"); o.say("${k[1]}"); o.say("$y") })', "ArcNums": 'o.say("${x.len()}"); for y in x { o.say("$y") }', "VecString": 'o.say("${x.len()}"); for y in x { o.say(y) }',
    "Plain": 'o.say("${x.a}"); o.say("${x.b.0}"); o.say("${x.b.1}")', "Owned": 'o.say(x.name); o.say("${x.n}")',
    "Enum": 'match x { .Empty => o.say("empty"), .Number(n) => o.say("$n"), .Text { text } => o.say(text) }',
    "Copied": 'o.say("${x.number()}")', "Tag": 'o.say("${x.number()}")', "Obj": "o.say(x.name())", "Call": 'o.say("${x.call(1)}")', "T": "o.value(shown_{I}(x))",
    "VecT": 'o.say("${x.len()}"); for y in x { o.value(shown_{I}(y)) }',
    "MapT": 'o.say("${x.len()}"); for y in x { o.say("${y.0}"); o.value(shown_{I}(y.1)) }',
    "Shelf": 'o.say("${x.len()}"); for i in 0..x.len() { if x.at(i) is .Some(y) { o.value(shown_{I}(y)) } }',
    "Roll": 'o.say("${x.len()}"); for i in 0..x.len() { if x.at(i) is .Some(y) { o.value(shown_{I}(y)) } }',
    "Strip": 'o.say("${x.len()}"); for i in 0..x.len() { if x.at(i) is .Some(y) { o.value(shown_{I}(y)) } }',
    "str": "o.say(x)", "SliceU64": 'o.say("${x.len()}"); for y in x { o.say("$y") }', "Spans": 'o.say("${x.len()}"); for y in x { o.say("${y.0}"); o.say("${y.1}") }', "RefT": "o.value(shown_{I}(x))",
    "SliceT": 'o.say("${x.len()}"); for i in 0..x.len() { o.value(shown_{I}(x.get(i))) }', "RefObj": "o.say(x.name())",
    "MutT": "o.value(shown_{I}(x.get()))", "MutObj": "o.say(x.name())",
    "MutsT": 'o.say("${x.len()}"); for i in 0..x.len() { o.value(shown_{I}(x.get(i))) }', "MutsU64": 'o.say("${x.len()}"); for i in 0..x.len() { o.say("${x.get(i)}") }',
}
# What ends a value of its own, after it is shown.
B_END = {"Obj": "x.release()", "Steps": 'let all = move x; while all.next() is .Some(y) { o.say("$y") }; all.release()', "Call": "x.release()", "Shelf": "x.release()", "Roll": "x.release()", "T": "std.Ends.end<{T}>(move x)", "VecT": "for y in move x { std.Ends.end<{T}>(move y) }", "MapT": "for y in move x { let (_, y) = move y; std.Ends.end<{T}>(move y) }", "MutT": "x.release()", "MutObj": "x.release()", "MutsT": "x.release()", "MutsU64": "x.release()"}

def b_make(x, inst):
    if is_apart(x): x = ("pair", x[1], x[1])
    if is_itself(x): x = x[1]
    if is_leaf(x): return B_MAKE[x[0]].replace("{T}", inst.type).replace("{I}", inst.key)
    parts = [f"mk_{name(part)}_{inst.key}(mut s)" for part in x[1:]]
    of = blood(x[1], inst.type)
    return {
        "opt": "if s.some() {{ .Some({0}) }} else {{ .None }}", "pair": "({0}, {1})", "arr": "[{0}, {0}]",
        "vec": "{{ let v = Vec.new_linear<" + of + ">(); for _ in 0..s.count() {{ v.push_linear(move {0}) }}; v }}",
        "box": "std.Box.new({0})", "res": "if s.some() {{ .Ok({0}) }} else {{ .Err({1}) }}",
        "bnd": "if !s.some() {{ .Unbounded }} else if s.k % 4 < 2 {{ .Included({0}) }} else {{ .Excluded({0}) }}",
    }[x[0]].format(*parts)

def b_show(x, inst, moved):
    x = seen(x)
    if is_apart(x): x = ("pair", x[1], x[1])
    if is_itself(x): x = x[1]
    if is_leaf(x):
        # Only what may change an iterator can show what it gives.
        text = "; ".join(filter(None, [B_SHOW.get(x[0]), B_END[x[0]] if moved else None])) or "let _ = x"
        return text.replace("{T}", inst.type).replace("{I}", inst.key)
    calls = []
    for part in x[1:]:
        own = moved and is_linear(part)
        calls.append((f"sh_{name(part)}_{inst.key}" + ("" if own else "_v"), "move " if own else ""))
    show = [f"{f}({move}%s, mut o)" for f, move in calls]
    m = "move " if moved else ""
    all = {
        "opt": f'match {m}x {{ .Some(y) => {{ o.say("some"); {show[0] % "y"} }}, .None => o.say("none") }}',
        "bnd": f'match {m}x {{ .Included(y) => {{ o.say("from"); {show[0] % "y"} }}, .Excluded(y) => {{ o.say("after"); {show[0] % "y"} }}, .Unbounded => o.say("all") }}',
        "vec": f'o.say("${{x.len()}}"); for y in {m}x {{ {show[0] % "y"} }}',
        "box": show[0] % ("std.Box.into_inner(move x)" if moved else "x.view()"),
    }
    if x[0] == "pair":
        if moved: return f"let (a, b) = move x; {show[0] % 'a'}; {show[1] % 'b'}"
        return f"{show[0] % 'x.0'}; {show[1] % 'x.1'}"
    if x[0] == "arr":
        if moved: return f"for y in move x {{ {show[0] % 'y'} }}"
        return f"{show[0] % 'x[0]'}; {show[0] % 'x[1]'}"
    if x[0] == "res":
        return f'match {m}x {{ .Ok(y) => {{ o.say("ok"); {show[0] % "y"} }}, .Err(y) => {{ o.say("err"); {show[1] % "y"} }} }}'
    return all[x[0]]

# ---- the places

# The state of a closure that Rust keeps. It has a text, so that what the closure gives could borrow from it.
STATE = "(seed, pattern, long(seed))"

# What the import calls its own locals. A parameter after the value has one of these names, and arrives as it was passed.
NAMES = """a0 a1 answer all boxed call element error given0 given_words held held0 i inner item key len lent map n need number
one out owner part0_0 parts place place0 reply room run said sent set size sizes slot some state status taken text this to
token value value_words word0_0 words words0 x_words""".split()

class Case:
    """One function: its source in Rust, and the lines of its test for one seed and pattern."""
    def __init__(self, place, x, i):
        self.place, self.name = place, f"{place}_{name(x)}"
        self.x = x
        insts = [t for t in INSTS if t.copies] if has(x, "RefT", "SliceT", "Strip") and place.startswith("param") else INSTS
        # Blood has no way to take an array of values apart that each need an end.
        if "arr" in kinds(x): insts = [t for t in insts if t.copies]
        # A list of borrows is copied.
        if copies_t(x): insts = [t for t in insts if t.copies]
        # Bug 28 in docs/status.md: the test takes this one apart and puts it together again.
        if x[:1] == ("opt",) and x[1] == ("res", ("RefT",), x[1][-1]): insts = [t for t in insts if t.key != "number"]
        self.inst = insts[i % len(insts)]
        self.i = i
        self.next = NAMES[i % len(NAMES)]

    def of(self, inst):
        self.inst = inst
        return self

    def generics(self, *more):
        life = ["'a"] if borrows(self.x) and self.place in ("result", "fallible", "error", "awaited", "started") else []
        bound = "T: Clone" if self.place in ("param", "param_awaited", "change") and has(self.x, "RefT", "SliceT", "Strip") else "T"
        if self.place in ("param_started", "param_kept", "started", *KEPT) and has_t(self.x): bound = "T: Send + 'static"
        if life: bound += " + 'a" if ":" in bound else ": 'a"
        all = life + ([bound] if has_t(self.x) else []) + list(more)
        return f"<{', '.join(all)}>" if all else ""

    def source_params(self):
        """What a function needs that makes a value, how it does that, and the arguments in Blood with what is made before and after."""
        x, t = self.x, self.inst.type
        rust_params, setup, args, before, after = ["seed: u64", "pattern: u64"], ["let s = &mut Src::new(seed, pattern);"], ["seed", "pattern"], [], []
        count = values(x)
        life = "'a " if self.place in ("result", "fallible", "error", "awaited", "started") else ""
        if has(x, "T", "VecT", "MapT", "Shelf", "Roll"):
            rust_params.append("values: Vec<T>")
            setup.append("s.values = values.into_iter().map(Some).collect();")
            before.append(f"let values = Vec.new_linear<{t}>(); for i in 500u64..{500 + count} {{ values.push_linear(move el_{self.inst.key}(i)) }}")
            args.append("move values")
        if has(x, "RefT", "SliceT", "Strip", "MutT", "MutsT"):
            mutable = has(x, "MutT", "MutsT")
            rust_params.append(f"shelf: &{life}{'mut ' if mutable else ''}Shelf<T>")
            setup.append("s.changed = &mut shelf.0;" if mutable else "s.lent = &shelf.0;")
            before.append(f"let shelf = kinds.Shelf.new<{t}>(); for i in 500u64..{500 + count} {{ shelf.push(el_{self.inst.key}(i)) }}")
            args.append("mut shelf" if mutable else "shelf")
            after.append("shelf.release()")
        elif borrows(x) and life:
            mutable = has(x, "MutObj", "MutsU64")
            rust_params.append(f"owner: &{life}{'mut ' if mutable else ''}Obj")
            before.append("let owner = kinds.Obj.new(1)")
            args.append("mut owner" if mutable else "owner")
            after.append("owner.release()")
        if not has_t(x): setup = [line.replace("Src::new", "Src::<()>::new") for line in setup]
        return rust_params, " ".join(setup), args, before, after

    def shown(self, value="x"):
        """Shows a value of Rust's: the text, and the values of the type parameter."""
        if has_t(self.x): return f"let mut o = Out::new(); sh_{name(self.x)}({value}, &mut o); (o.text, o.values)", "(String, Vec<T>)"
        return f"let mut o = Out::<()>::new(); sh_{name(self.x)}({value}, &mut o); o.text", "String"

    def rust(self):
        x, place, n = self.x, self.place, name(self.x)
        call_kind = ["FnOnce", "Fn", "FnMut"][self.i % 3]
        kind = "impl " + call_kind
        mutable = "mut " if self.i % 3 == 2 else ""
        attr = "#[blood::visible]\n"
        if place in ("param", "param_awaited", "param_started"):
            body, gives = self.shown()
            is_async = "" if place == "param" else "async "
            wait = "" if place == "param" else "turn().await; "
            return f"{attr}pub {is_async}fn {self.name}{self.generics()}(x: {rust(x, '')}, {self.next}: u64) -> {gives} {{ assert_eq!({self.next}, 4242); {wait}{body} }}\n"
        if place == "change":
            body, gives = self.shown("old")
            params, setup, *_ = self.source_params()
            return f"{attr}pub fn {self.name}{self.generics()}(x: &mut {rust(x, '')}, {', '.join(params)}) -> {gives} {{ {setup} let old = std::mem::replace(x, mk_{n}(s)); {body} }}\n"
        if place in ("answer", "answer_ok", "answer_err", "kept_answer"):
            body, gives = self.shown()
            of = rust(x)
            made = {"answer": of, "answer_ok": f"Result<{of}, String>", "answer_err": f"Result<u64, {of}>", "kept_answer": of}[place]
            call = {"answer": "let x = f();", "kept_answer": "let x = f();", "answer_ok": "let x = f().unwrap();", "answer_err": "let x = f().unwrap_err();"}[place]
            if place == "kept_answer":
                return f"{attr}pub fn {self.name}{self.generics()}({mutable}f: Box<dyn {call_kind}() -> {of} + Send>) -> {gives} {{ {call} {body} }}\n"
            return f"{attr}pub fn {self.name}{self.generics()}({mutable}f: {kind}() -> {made}) -> {gives} {{ {call} {body} }}\n"
        if place == "element":
            return f"#[blood::expose(methods = [new, push_back, pop_back])]\npub type {self.name}{'<T>' if has_t(x) else ''} = std::collections::VecDeque<{rust(x)}>;\n"
        params, setup, *_ = self.source_params()
        if place in ("both", "kept_both", "changed_both", "kept_changed"):
            body, gives = self.shown()
            of = rust(x)
            if place in CHANGED:
                type = f"impl FnMut(&mut {of}) -> {of}" if place == "changed_both" else f"Box<dyn FnMut(&mut {of}) -> {of} + Send>"
                body = body.replace(f"sh_{n}(x, &mut o);", f"sh_{n}(x, &mut o); sh_{n}(y, &mut o);")
                return f"{attr}pub fn {self.name}{self.generics()}({', '.join(params)}, mut f: {type}) -> {gives} {{ {setup} let mut x = mk_{n}(s); let y = f(&mut x); {body} }}\n"
            if borrows(x): kind = "impl for<'a> " + call_kind
            type = f"{kind}({of}) -> {of}" if place == "both" else f"Box<dyn {call_kind}({of}) -> {of} + Send>"
            return f"{attr}pub fn {self.name}{self.generics()}({', '.join(params)}, {mutable}f: {type}) -> {gives} {{ {setup} let x = f(mk_{n}(s)); {body} }}\n"
        if place in ("arg", "arg_changed", "kept_arg"):
            of = rust(x, "")
            if place == "arg_changed":
                body, gives = self.shown()
                return f"{attr}pub fn {self.name}{self.generics()}({', '.join(params)}, mut f: impl FnMut(&mut {of}) -> String) -> (String, {gives[1:-1] if has_t(x) else gives}) {{ {setup} let mut x = mk_{n}(s); let said = f(&mut x); {body.replace('(o.text, o.values)', '(said, o.text, o.values)') if has_t(x) else body.replace('; o.text', '; (said, o.text)')} }}\n"
            if place == "kept_arg":
                return f"{attr}pub fn {self.name}{self.generics()}({', '.join(params)}, {mutable}f: Box<dyn {call_kind}({of}) -> String + Send>) -> String {{ {setup} f(mk_{n}(s)) }}\n"
            return f"{attr}pub fn {self.name}{self.generics()}({', '.join(params)}, {mutable}f: {kind}({of}) -> String) -> String {{ {setup} f(mk_{n}(s)) }}\n"
        of = rust(x)
        head = f"{attr}pub {'async ' if place in ('awaited', 'started') else ''}fn {self.name}{self.generics()}({', '.join(params)})"
        wait = "turn().await; " if place in ("awaited", "started") else ""
        if place == "fallible": return f"{head} -> Result<{of}, String> {{ if seed == 0 {{ return Err(\"no value\".into()) }} {setup} Ok(mk_{n}(s)) }}\n"
        if place == "error": return f"{head} -> Result<u64, {of}> {{ {setup} Err(mk_{n}(s)) }}\n"
        return f"{head} -> {of} {{ {wait}{setup} mk_{n}(s) }}\n"

    # ---- in Blood

    def made(self, seed="seed"): return f"mk_{name(self.x)}_{self.inst.key}(mut src({seed}, pattern))"

    def put(self, new):
        """Another value in the place of `x`. One that needs an end gets it first."""
        if self.inst.copies or not has_t(self.x): return f"x = {new}"
        return f"let old = move x; x = {new}; let _ = {self.show('old', True)}"

    def show(self, value, moved=None):
        """An expression for what a value of Blood's is."""
        moved = is_linear(self.x) if moved is None else moved
        return f"said_{name(self.x)}_{self.inst.key}{'' if moved else '_v'}({'move ' if moved else ''}{value})"

    def said(self, value):
        """An expression for what Rust has shown."""
        if has_t(self.x): return f"said_of_{self.inst.key}(move {value})"
        return f'"${{{value}}}|"'

    def blood(self):
        x, place, f = self.x, self.place, f"kinds.{self.name}"
        lines = []
        def compare(got, want): lines.append(f'same("{self.name}", pattern, {got}, {want})')
        own = self.show(self.made() if is_linear(x) else self.made())
        if place in ("param", "param_awaited", "param_started"):
            y = self.owned_of_borrow()
            made = f"mk_{name(y)}_{self.inst.key}(mut src(seed, pattern))"
            lines.append(f"let value = {made}")
            take = "move " if is_linear(x) else ""
            call = f"kinds.start_{self.name}" if place == "param_started" else f
            # An `Option` is of what is lent, and Blood has to say so. Each part of a tuple with a borrow is an argument.
            lent = [{"RefObj": "kinds.lent({})", "SliceT": "{}.view_of()", "Strip": "kinds.unrolled({})", "SliceU64": "{}.view_of()"}.get(part[0], "{}") for part in x[1:]]
            if borrows(x) and x[0] == "opt":
                # A text is a `view` of one, too, so the value says nothing of the type.
                of = f"<{self.inst.type}>" if has(x, "RefT") else ""
                lines.append(f"let got = if value is .Some(some) {{ {call}{of}(.Some({lent[0].format('some')}), 4242) }} else {{ {call}{of}(.None, 4242) }}")
            else:
                if is_apart(x) or is_split(x):
                    lines.append(f"let (left, right) = {take}value")
                    given = ", ".join(("move " if is_linear(part) else "") + side for part, side in zip(x[1:] if is_split(x) else x[1:] * 2, ("left", "right")))
                else: given = f"{lent[0].format('value.0')}, {lent[1].format('value.1')}" if borrows(x) and x[0] == "pair" else "kinds.unrolled(value)" if x == ("Strip",) else f"{take}value"
                lines.append(f"let got = {call}({given}, 4242){'.wait()' if place == 'param_started' else ''}")
            compare(self.said("got"), self.of_owned(y).show(made))
            if y != x and is_linear(y): lines.append(f"let _ = {self.of_owned(y).show('value')}")
            return lines
        if place == "change":
            lines.append(f"let value = {self.made()}")
            _, _, args, before, after = self.source_params()
            args = [a.replace("seed", "seed + 50") for a in args]
            lines += before
            lines.append(f"let got = {f}(mut value, {', '.join(args)})")
            compare(self.said("got"), own)
            compare(self.show("value"), self.show(self.made("seed + 50")))
            return lines + after
        if place in ("answer", "answer_ok", "answer_err", "kept_answer"):
            t = f"<{self.inst.type}>" if has_t(x) and place != "kept_answer" else ""
            e = f"std.Result<{blood(x, self.inst.type)}, str>.Ok(" if place == "answer_ok" else f"std.Result<u64, {blood(x, self.inst.type)}>.Err(" if place == "answer_err" else ""
            value = f"{e}{self.made()})" if e else self.made()
            if place == "kept_answer":
                lines.append(f"let got = {f}({STATE}, {{ {self.state()}state => {value.replace('(seed, pattern)', '(state.0, state.1)')} }})")
            else:
                lines.append(f"let got = {f}{t}({{ => {value} }})")
            compare(self.said("got"), own)
            return lines
        if place == "element":
            lines.append(f"let all = {f}.new{'<' + self.inst.type + '>' if has_t(x) else ''}()")
            move = "move " if is_linear(x) else ""
            for seed in ("seed", "seed + 50"):
                if is_apart(x) or is_split(x):
                    given = ", ".join(("move " if is_linear(part) else "") + side for part, side in zip(x[1:] if is_split(x) else x[1:] * 2, ("left", "right")))
                    lines += [f"let (left, right) = {self.made(seed)}", f"all.push_back({given})"]
                else: lines.append(f"all.push_back({self.made(seed)})")
            for seed in ("seed + 50", "seed"):
                lines.append(f"if {move}all.pop_back() is .Some(e) {{ {self.error_line(self.show(self.made(seed)))} }} else {{ assert false }}")
            return lines + ["all.release()"]
        _, _, args, before, after = self.source_params()
        lines += before
        if place in ("both", "kept_both", "changed_both", "kept_changed"):
            state_arg, state = (f"{STATE}, ", f"{'mut ' if place == 'kept_changed' else self.state()}state, ") if place in KEPT else ("", "")
            if place in CHANGED:
                new, old = self.made("seed + 50"), self.made()
                if place in KEPT: new, old = new.replace("seed + 50, pattern", "state.0 + 50, state.1"), old.replace("(seed, pattern)", "(state.0, state.1)")
                lines.append(f"let got = {f}({', '.join(args)}, {state_arg}{{ {state}mut x => {self.put(new)}; {old} }})")
                own = "move " if is_linear(x) else ""
                show = f"sh_{name(x)}_{self.inst.key}{'' if own else '_v'}"
                lines += ["let both = Out {}", f"{show}({own}{self.made('seed + 50')}, mut both)", f"{show}({own}{self.made()}, mut both)"]
                compare(self.said("got"), "both.all()")
                return lines + after
            lines.append(f"let got = {f}({', '.join(args)}, {state_arg}{{ {state}{self.moved()}x => x }})")
            compare(self.said("got"), self.expected() if borrows(x) else own)
            return lines + after
        if place in ("arg", "kept_arg", "arg_changed"):
            if place == "arg_changed":
                n = name(x)
                shown = self.show("x", False)
                lines.append(f"let (said, {'text, values' if has_t(x) else 'text'}) = {f}({', '.join(args)}, {{ mut x => let said = {shown}; {self.put(self.made('seed + 50'))}; said }})")
                compare("said", own)
                compare(self.said("(text, values)") if has_t(x) else self.said("text"), self.show(self.made("seed + 50")))
                return lines + after
            mode = "mut " if has(x, "MutObj", "MutT", "MutsT", "MutsU64") else self.moved()
            moved = mode == "move " and is_linear(x)
            # The value itself, and no place to put one.
            shown = Case(place, ("T",), self.i).of(self.inst).show("x", False) if x == ("MutT",) else self.show("x", moved)
            state_arg, state = (f"{STATE}, ", f"{self.state()}_, ") if place == "kept_arg" else ("", "")
            lines.append(f"let got = {f}({', '.join(args)}, {state_arg}{{ {state}{mode}x => {shown} }})")
            compare("got", own if not borrows(x) else self.expected())
            return lines + after
        want = self.expected() if borrows(x) else own
        # Nothing else says for which type a tag is. What takes an `Obj` that it borrows has a type parameter for that,
        # too, but for an operation that may change it.
        lent = ", kinds.Obj" if "owner" in args or "mut owner" in args and place != "started" else ""
        of = f"<{self.inst.type}{lent}>" if has(x, "Tag") and not has(x, "T", "VecT", "MapT", "Shelf", "Roll", "RefT", "SliceT", "Strip", "MutT", "MutsT") else ""
        call = f"{'kinds.start_' + self.name if place == 'started' else f}{of}({', '.join(args)}){'.wait()' if place == 'started' else ''}"
        if place in ("error", "fallible"):
            if borrows(x) and place == "error":
                lines += [f"defer {{ {line} }}" for line in after]
                return lines + [f"match move {call} {{", "    .Ok(_) => { assert false }", "    .Err(e) => {"] + self.compared("e", want) + ["    }", "}"]
            if borrows(x):
                return lines + [f"defer {{ {line} }}" for line in after] + [f"let got = {call}?"] + self.compared("got", want)
            lines.append(f"let got = {'try ' if place == 'fallible' or is_failure(x) else ''}{call}")
            lines.append(f"if move got is .{'Err' if place == 'error' else 'Ok'}(e) {{ {self.error_line(want)} }} else {{ assert false }}")
            return lines + after
        lines.append("{")
        if x[0] == "opt" and x[1][0] == "res" and borrows(x):
            # Blood has it the other way round, unless it is data of any size, as an object is: an error, or an `Option`.
            lines += [f"let turned = try {call}", f"let got: {blood(x, self.inst.type)} = match move turned {{ .Ok(all) => match move all {{ .Some(ok) => .Some(.Ok({self.moved_if_linear()}ok)), .None => .None }}, .Err(e) => .Some(.Err(e.message)) }}"]
        else: lines.append(f"let got = {call}")
        lines += self.compared("got", want)
        lines.append("}")
        return lines + after

    def compared(self, got, want):
        """Compares a result. One that borrows cannot be moved to another function together with what it owns."""
        x = ("pair", self.x[1], self.x[1]) if is_apart(self.x) else self.x
        if not (x[0] == "pair" and borrows(x) and is_linear(x)): return [f'same("{self.name}", pattern, {self.show(got)}, {want})']
        lines = [f"let (left, right) = move {got}", "let o = Out {}"]
        for part, value in zip(x[1:], ("left", "right")):
            own = is_linear(part)
            lines.append(f"sh_{name(part)}_{self.inst.key}{'' if own else '_v'}({'move ' if own else ''}{value}, mut o)")
        return lines + [f'same("{self.name}", pattern, o.all(), {want})']

    def error_line(self, want):
        return f'same("{self.name}", pattern, {self.show("e")}, {want})'

    def moved_if_linear(self): return "move " if is_linear(self.x) else ""

    def moved(self):
        """How a closure gets the value."""
        return "move " if has(self.x, "T", "VecT", "MapT", "Shelf", "Roll", "Obj", "String", "Owned", "VecU64", "VecString", "ArcNums", "Keyed", "Enum", "OsPath", "PathCow", "Spans") or self.is_streamed() else ""

    def state(self):
        """How a closure that Rust keeps gets its state."""
        return ["move ", "", "mut "][self.i % 3]

    def is_streamed(self):
        def held(x): return not is_itself(x) and x[0] in ("vec", "box", "res") or not is_leaf(x) and any(held(part) for part in x[1:])
        return held(self.x)

    def of_owned(self, y): return Case(self.place, y, self.i).of(self.inst)

    def owned_of_borrow(self):
        return owned(self.x)

    def expected(self):
        """What a value with borrows is, from the same one that owns all it has."""
        y = Case(self.place, self.owned_of_borrow(), self.i)
        y.inst = self.inst
        return y.show(y.made())

# Where Rust gets a closure that it may keep, and where Blood changes what a closure gets.
KEPT = ["kept_arg", "kept_answer", "kept_both", "kept_changed"]
CHANGED = ["arg_changed", "changed_both", "kept_changed"]
ANSWERS = ["answer", "answer_ok", "answer_err", "kept_answer", "both", "kept_both", "changed_both", "kept_changed"]

PLACES = [
    "both", "kept_both", "changed_both", "kept_changed",
    "param", "change", "result", "fallible", "error", "arg", "arg_changed", "answer", "answer_ok", "answer_err", "kept_arg", "kept_answer",
    "param_awaited", "param_started", "awaited", "started", "element",
]

def is_error_text(x):
    """A text, and what is no data but inside of something that only data is in."""
    if x[0] == "box" and is_error_text(x[1]): return True
    within = kinds(x) & {"vec", "box", "res", "arr", "VecString", "ArcNums", "Keyed", "OsPath", "PathCow"}
    # No bound has an object.
    if "bnd" in kinds(x) and has(x, "Obj"): return True
    return bool(x in (("String",), ("str",)) or "arr" in within and within - {"arr"} and has(x, "Obj"))

def is_failure(x):
    """What a function of Blood's can fail with: a struct or an enum that has a name, and is data. It gives a `Result` for
    any other error."""
    return x[0] in ("Plain", "Owned", "Enum")

def is_simple_borrow(x):
    """A borrow alone, in an `Option`, or next to something that is copied."""
    copied = ("u64", "bool", "char", "f64", "unit", "Ordering", "Duration", "Plain")
    return is_leaf(x) or x[0] == "opt" and is_leaf(x[1]) or x[0] == "pair" and all(borrows(p) and is_leaf(p) or p[0] in copied for p in x[1:])

def wanted(place, x):
    """Whether the place can have the type at all, for reasons of Rust's or of this program's."""
    if borrows(x):
        # It can lend what it gets, but not make a borrow of nothing.
        if place == "both": return is_simple_borrow(x) and not has_t(x) and not is_linear(x)
        if place in ("change", *ANSWERS, "arg_changed", "param_started", "element"): return False
        # What is changed is in "change". The others are made here of a value that has all of it.
        if place in ("param", "param_awaited") and (has(x, "MutT", "MutObj", "MutsT", "MutsU64") or not is_simple_borrow(x)): return False
    if has(x, *NAMELESS) and place not in ("result", "fallible", "awaited", "started"): return False
    # The two would have to come from two containers.
    if has(x, "MutT", "MutsT") and has(x, "RefT", "SliceT", "Strip"): return False
    # That is a function that can fail: see "fallible".
    if place in ("result", "awaited", "started") and x[0] == "res": return False
    # An error that cannot cross as it is crosses as its text, with no parts to compare.
    if place == "error" and is_error_text(x): return False
    # A closure changes an object through its methods, and puts no other in its place.
    if place in CHANGED and x in (("Obj",), ("Shelf",), ("Roll",)): return False
    return True

def types(depth):
    leaf = [(l,) for l in LEAVES + BORROWS]
    levels = [leaf]
    for _ in range(depth - 1):
        inner = levels[-1]
        next = []
        for x in inner:
            next += [("opt", x), ("pair", x, ("u64",)), ("pair", ("u64",), x), ("arr", x), ("vec", x), ("box", x), ("bnd", x), ("res", x, ("String",))]
        levels.append(next)
    # Each two leaves next to each other.
    pairs = [("pair", (a,), (b,)) for a in LEAVES + BORROWS for b in LEAVES + BORROWS if a != "u64" and b != "u64"]
    return [x for level in levels for x in level] + (pairs if depth > 1 else [])

def program(cases):
    used, insts = {}, {}
    def add(x, inst=None):
        if inst is None:
            if name(x) in used: return
            used[name(x)] = x
        else:
            if (name(x), inst.key) in insts: return
            insts[name(x), inst.key] = (x, inst)
        if not is_leaf(x):
            for part in x[1:]: add(part, inst)
    for c in cases:
        add(c.x)
        for x in (c.x, c.owned_of_borrow()): add(x, c.inst)
    krate = RUST_HEAD
    for n, x in used.items():
        life = "'a, " if borrows(x) else ""
        lent = "'a" if borrows(x) else "'_"
        type = rust(x)
        # It borrows nothing of `s` itself.
        for nameless in NAMELESS: type = type.replace(RUST[nameless], f"{RUST[nameless]} + use<{life}T>")
        krate += f"fn mk_{n}<{life}T>(s: &mut Src<{lent}, T>) -> {type} {{ {r_make(x)} }}\n"
        if not has(x, "MutT", "MutObj", "MutsT", "MutsU64"):
            bound = ": Clone" if has(x, "RefT", "SliceT", "Strip") else ""
            krate += f"fn sh_{n}<T{bound}>(x: {rust(x, '')}, o: &mut Out<T>) {{ {r_show(x)} }}\n"
    for c in cases: krate += "\n" + c.rust()
    source = BLOOD_HEAD
    source += '\npriv fn same(name: str, pattern: u64, got: str, want: str) { assert "$name, pattern $pattern: $got" == "$name, pattern $pattern: $want" }\n'
    for inst in {c.inst.key: c.inst for c in cases}.values():
        source += f"\npriv fn el_{inst.key}(n: u64) -> {inst.type} needs {{ kinds.Rust }} {{ {inst.make} }}\n"
        source += f"priv fn shown_{inst.key}(x: {inst.type}) -> str needs {{ kinds.Rust }} {{ {inst.show} }}\n"
        source += f"priv fn said_of_{inst.key}(move said: (str, Vec<{inst.type}>)) -> str needs {{ kinds.Rust }} {{\n    let (text, values) = move said\n    let all: Vec<str> = [shown_{inst.key}(one) for one in values]\n    for one in move values {{ std.Ends.end<{inst.type}>(move one) }}\n    \"$text|${{std.text.join(all, \",\")}}\"\n}}\n"
    for (n, key), (x, inst) in insts.items():
        type = blood(x, inst.type)
        if not borrows(x): source += f"\npriv fn mk_{n}_{key}(mut s: Src) -> {type} needs {{ kinds.Rust }} {{ {b_make(x, inst)} }}\n"
        for moved in ([True, False] if is_linear(x) else [False]):
            v, m = ("", "move ") if moved else ("_v", "")
            source += f"priv fn sh_{n}_{key}{v}({m}x: {type}, mut o: Out) needs {{ kinds.Rust }} {{ {b_show(x, inst, moved)} }}\n"
            source += f"priv fn said_{n}_{key}{v}({m}x: {type}) -> str needs {{ kinds.Rust }} {{ let o = Out {{}}; sh_{n}_{key}{v}({m}x, mut o); o.all() }}\n"
    for c in cases:
        body = "\n".join("            " + line for line in c.blood())
        if c.place.endswith("started"): body = "            // needs threads\n" + body
        source += f'\ntest "{c.name}" {{\n    provide {{ kinds.Rust }} {{\n        for pattern in 0u64..3 {{\n            let seed: u64 = 100\n{body}\n        }}\n    }}\n}}\n'
    return krate, source

def cases_of(depth, shard=(0, 1)):
    """All cases of a depth, or every n-th from the one on. The type of Blood that a case has depends on its number, so it
    stays the same whatever is left out."""
    cases = [(place, x) for x in types(depth) for place in PLACES if wanted(place, x)]
    cases = [Case(place, x, i) for i, (place, x) in enumerate(dict.fromkeys(cases))]
    at, of = shard
    return [c for i, c in enumerate(cases) if i % of == at]

def met(c):
    """What a case shows: each kind in its place, each kind in each other one, and in its place the three that cross word by
    word in each other."""
    def links(x): return set() if is_leaf(x) else {(x[0], i, part) for i, part in enumerate(x[1:])}.union(*(links(part) for part in x[1:]))
    all = links(c.x)
    return {(c.place, kind) for kind in kinds(c.x)} | {(a, i, b[0]) for a, i, b in all} | {(c.place, a, b[0]) for a, i, b in all if {a, b[0]} <= {"opt", "pair", "arr"}}

@functools.cache
def named():
    """The cases that features.toml has as tests."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../features.toml")) as file:
        return set(re.findall(r"e2e/kinds/src/kinds_tests\.blood: (\w+)", file.read()))

def candidates(refused, works, many):
    """Up to `many` cases that were not tried yet for each thing that no case in `works` shows. What is refused in every case
    of depth 2 is not looked for in larger ones, but for `Result`, which has a place of its own when nothing is around it."""
    shown = [(c.name in refused, met(c)) for c in cases_of(2)]
    hopeless = set().union(*(all for no, all in shown if no)) - set().union(*(all for no, all in shown if not no))
    # Those that show most come first, so that few are enough.
    cases = sorted(((c, met(c)) for c in cases_of(3)), key=lambda one: -len(one[1]))
    done = {one for one in hopeless if one[0] != "res"}.union(*(all for c, all in cases if c.name in works))
    found, chosen = {}, []
    for c, all in cases:
        if c.name in refused or c.name in works: continue
        new = [one for one in all - done if found.get(one, 0) < many]
        if new or c.name in named(): chosen.append(c)
        for one in new: found[one] = found.get(one, 0) + 1
    return chosen

def quick(works):
    """A few of the cases that work, which together show all that the others do, and each that features.toml names."""
    cases = [(c, met(c)) for c in cases_of(3) if c.name in works]
    chosen = [c for c, _ in cases if c.name in named()]
    seen = set().union(*map(met, chosen))
    left = [(c, all) for c, all in cases if all - seen]
    while left:
        # Whatever has most that is new comes first.
        case, all = max(left, key=lambda one: len(one[1] - seen))
        seen |= all
        chosen.append(case)
        left = [(c, all) for c, all in left if all - seen]
    return chosen
