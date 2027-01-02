//! Made by `e2e/kinds/generate.py`: one function for each kind of value in each place.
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

fn mk_String<T>(s: &mut Src<'_, T>) -> String { long(s.next()) }
fn sh_String<T>(x: String, o: &mut Out<T>) { o.say(x); }
fn mk_VecU64<T>(s: &mut Src<'_, T>) -> Vec<u64> { (0..s.count()).map(|_| s.next()).collect() }
fn sh_VecU64<T>(x: Vec<u64>, o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y); } }
fn mk_Copied<T>(s: &mut Src<'_, T>) -> Copied { Copied::new(s.next()) }
fn sh_Copied<T>(x: Copied, o: &mut Out<T>) { o.say(x.number()); }
fn mk_T<T>(s: &mut Src<'_, T>) -> T { s.value() }
fn sh_T<T>(x: T, o: &mut Out<T>) { o.say("T"); o.values.push(x); }
fn mk_str<'a, T>(s: &mut Src<'a, T>) -> &'a str { keep(String::leak(long(s.next()))) }
fn sh_str<T>(x: &str, o: &mut Out<T>) { o.say(x); }
fn mk_SliceU64<'a, T>(s: &mut Src<'a, T>) -> &'a [u64] { { let all: Vec<u64> = (0..s.count()).map(|_| s.next()).collect(); keep(Vec::leak(all)) } }
fn sh_SliceU64<T>(x: &[u64], o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y); } }
fn mk_RefT<'a, T>(s: &mut Src<'a, T>) -> &'a T { s.lent() }
fn sh_RefT<T: Clone>(x: &T, o: &mut Out<T>) { o.say("T"); o.values.push(x.clone()); }
fn mk_res_pair_u64_VecString_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Vec<String>), String> { if s.some() { Ok(mk_pair_u64_VecString(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_VecString_String<T>(x: Result<(u64, Vec<String>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_VecString(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_VecString<T>(s: &mut Src<'_, T>) -> (u64, Vec<String>) { (mk_u64(s), mk_VecString(s)) }
fn sh_pair_u64_VecString<T>(x: (u64, Vec<String>), o: &mut Out<T>) { sh_u64(x.0, o); sh_VecString(x.1, o); }
fn mk_u64<T>(s: &mut Src<'_, T>) -> u64 { s.next() }
fn sh_u64<T>(x: u64, o: &mut Out<T>) { o.say(x); }
fn mk_VecString<T>(s: &mut Src<'_, T>) -> Vec<String> { (0..s.count()).map(|_| long(s.next())).collect() }
fn sh_VecString<T>(x: Vec<String>, o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y); } }
fn mk_res_pair_Obj_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Obj, u64), String> { if s.some() { Ok(mk_pair_Obj_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Obj_u64_String<T>(x: Result<(Obj, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Obj_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Obj_u64<T>(s: &mut Src<'_, T>) -> (Obj, u64) { (mk_Obj(s), mk_u64(s)) }
fn sh_pair_Obj_u64<T>(x: (Obj, u64), o: &mut Out<T>) { sh_Obj(x.0, o); sh_u64(x.1, o); }
fn mk_Obj<T>(s: &mut Src<'_, T>) -> Obj { Obj::new(s.next()) }
fn sh_Obj<T>(x: Obj, o: &mut Out<T>) { o.say(x.name()); }
fn mk_pair_opt_str_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a str>, u64) { (mk_opt_str(s), mk_u64(s)) }
fn sh_pair_opt_str_u64<T>(x: (Option<&str>, u64), o: &mut Out<T>) { sh_opt_str(x.0, o); sh_u64(x.1, o); }
fn mk_opt_str<'a, T>(s: &mut Src<'a, T>) -> Option<&'a str> { if s.some() { Some(mk_str(s)) } else { None } }
fn sh_opt_str<T>(x: Option<&str>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_str(y, o) } None => o.say("none") } }
fn mk_pair_u64_opt_bool<T>(s: &mut Src<'_, T>) -> (u64, Option<bool>) { (mk_u64(s), mk_opt_bool(s)) }
fn sh_pair_u64_opt_bool<T>(x: (u64, Option<bool>), o: &mut Out<T>) { sh_u64(x.0, o); sh_opt_bool(x.1, o); }
fn mk_opt_bool<T>(s: &mut Src<'_, T>) -> Option<bool> { if s.some() { Some(mk_bool(s)) } else { None } }
fn sh_opt_bool<T>(x: Option<bool>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_bool(y, o) } None => o.say("none") } }
fn mk_bool<T>(s: &mut Src<'_, T>) -> bool { s.next() % 2 == 0 }
fn sh_bool<T>(x: bool, o: &mut Out<T>) { o.say(x); }
fn mk_opt_pair_bool_u64<T>(s: &mut Src<'_, T>) -> Option<(bool, u64)> { if s.some() { Some(mk_pair_bool_u64(s)) } else { None } }
fn sh_opt_pair_bool_u64<T>(x: Option<(bool, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_bool_u64(y, o) } None => o.say("none") } }
fn mk_pair_bool_u64<T>(s: &mut Src<'_, T>) -> (bool, u64) { (mk_bool(s), mk_u64(s)) }
fn sh_pair_bool_u64<T>(x: (bool, u64), o: &mut Out<T>) { sh_bool(x.0, o); sh_u64(x.1, o); }
fn mk_arr_pair_u64_bool<T>(s: &mut Src<'_, T>) -> [(u64, bool); 2] { [mk_pair_u64_bool(s), mk_pair_u64_bool(s)] }
fn sh_arr_pair_u64_bool<T>(x: [(u64, bool); 2], o: &mut Out<T>) { for y in x { sh_pair_u64_bool(y, o) } }
fn mk_pair_u64_bool<T>(s: &mut Src<'_, T>) -> (u64, bool) { (mk_u64(s), mk_bool(s)) }
fn sh_pair_u64_bool<T>(x: (u64, bool), o: &mut Out<T>) { sh_u64(x.0, o); sh_bool(x.1, o); }
fn mk_pair_arr_bool_u64<T>(s: &mut Src<'_, T>) -> ([bool; 2], u64) { (mk_arr_bool(s), mk_u64(s)) }
fn sh_pair_arr_bool_u64<T>(x: ([bool; 2], u64), o: &mut Out<T>) { sh_arr_bool(x.0, o); sh_u64(x.1, o); }
fn mk_arr_bool<T>(s: &mut Src<'_, T>) -> [bool; 2] { [mk_bool(s), mk_bool(s)] }
fn sh_arr_bool<T>(x: [bool; 2], o: &mut Out<T>) { for y in x { sh_bool(y, o) } }
fn mk_pair_res_bool_String_u64<T>(s: &mut Src<'_, T>) -> (Result<bool, String>, u64) { (mk_res_bool_String(s), mk_u64(s)) }
fn sh_pair_res_bool_String_u64<T>(x: (Result<bool, String>, u64), o: &mut Out<T>) { sh_res_bool_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_bool_String<T>(s: &mut Src<'_, T>) -> Result<bool, String> { if s.some() { Ok(mk_bool(s)) } else { Err(mk_String(s)) } }
fn sh_res_bool_String<T>(x: Result<bool, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_bool(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_res_char_String<T>(s: &mut Src<'_, T>) -> (u64, Result<char, String>) { (mk_u64(s), mk_res_char_String(s)) }
fn sh_pair_u64_res_char_String<T>(x: (u64, Result<char, String>), o: &mut Out<T>) { sh_u64(x.0, o); sh_res_char_String(x.1, o); }
fn mk_res_char_String<T>(s: &mut Src<'_, T>) -> Result<char, String> { if s.some() { Ok(mk_char(s)) } else { Err(mk_String(s)) } }
fn sh_res_char_String<T>(x: Result<char, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_char(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_char<T>(s: &mut Src<'_, T>) -> char { char::from_u32(960 + s.next() as u32 % 100).unwrap() }
fn sh_char<T>(x: char, o: &mut Out<T>) { o.say(x as u32); }
fn mk_arr_opt_u64<T>(s: &mut Src<'_, T>) -> [Option<u64>; 2] { [mk_opt_u64(s), mk_opt_u64(s)] }
fn sh_arr_opt_u64<T>(x: [Option<u64>; 2], o: &mut Out<T>) { for y in x { sh_opt_u64(y, o) } }
fn mk_opt_u64<T>(s: &mut Src<'_, T>) -> Option<u64> { if s.some() { Some(mk_u64(s)) } else { None } }
fn sh_opt_u64<T>(x: Option<u64>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_u64(y, o) } None => o.say("none") } }
fn mk_opt_arr_u64<T>(s: &mut Src<'_, T>) -> Option<[u64; 2]> { if s.some() { Some(mk_arr_u64(s)) } else { None } }
fn sh_opt_arr_u64<T>(x: Option<[u64; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_u64(y, o) } None => o.say("none") } }
fn mk_arr_u64<T>(s: &mut Src<'_, T>) -> [u64; 2] { [mk_u64(s), mk_u64(s)] }
fn sh_arr_u64<T>(x: [u64; 2], o: &mut Out<T>) { for y in x { sh_u64(y, o) } }
fn mk_res_vec_u64_String<T>(s: &mut Src<'_, T>) -> Result<Vec<u64>, String> { if s.some() { Ok(mk_vec_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_vec_u64_String<T>(x: Result<Vec<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_vec_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_vec_u64<T>(s: &mut Src<'_, T>) -> Vec<u64> { (0..s.count()).map(|_| mk_u64(s)).collect() }
fn sh_vec_u64<T>(x: Vec<u64>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_u64(y, o) } }
fn mk_res_box_u64_String<T>(s: &mut Src<'_, T>) -> Result<Box<u64>, String> { if s.some() { Ok(mk_box_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_box_u64_String<T>(x: Result<Box<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_box_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_box_u64<T>(s: &mut Src<'_, T>) -> Box<u64> { Box::new(mk_u64(s)) }
fn sh_box_u64<T>(x: Box<u64>, o: &mut Out<T>) { sh_u64(*x, o); }
fn mk_res_bnd_u64_String<T>(s: &mut Src<'_, T>) -> Result<std::ops::Bound<u64>, String> { if s.some() { Ok(mk_bnd_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_bnd_u64_String<T>(x: Result<std::ops::Bound<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_bnd_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_bnd_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<u64> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_u64(s)) } else { std::ops::Bound::Excluded(mk_u64(s)) } }
fn sh_bnd_u64<T>(x: std::ops::Bound<u64>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_vec_res_u64_String<T>(s: &mut Src<'_, T>) -> Vec<Result<u64, String>> { (0..s.count()).map(|_| mk_res_u64_String(s)).collect() }
fn sh_vec_res_u64_String<T>(x: Vec<Result<u64, String>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_res_u64_String(y, o) } }
fn mk_res_u64_String<T>(s: &mut Src<'_, T>) -> Result<u64, String> { if s.some() { Ok(mk_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_u64_String<T>(x: Result<u64, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_arr_bool<T>(s: &mut Src<'_, T>) -> (u64, [bool; 2]) { (mk_u64(s), mk_arr_bool(s)) }
fn sh_pair_u64_arr_bool<T>(x: (u64, [bool; 2]), o: &mut Out<T>) { sh_u64(x.0, o); sh_arr_bool(x.1, o); }
fn mk_res_pair_char_u64_String<T>(s: &mut Src<'_, T>) -> Result<(char, u64), String> { if s.some() { Ok(mk_pair_char_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_char_u64_String<T>(x: Result<(char, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_char_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_char_u64<T>(s: &mut Src<'_, T>) -> (char, u64) { (mk_char(s), mk_u64(s)) }
fn sh_pair_char_u64<T>(x: (char, u64), o: &mut Out<T>) { sh_char(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_char_String<T>(s: &mut Src<'_, T>) -> Result<(u64, char), String> { if s.some() { Ok(mk_pair_u64_char(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_char_String<T>(x: Result<(u64, char), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_char(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_char<T>(s: &mut Src<'_, T>) -> (u64, char) { (mk_u64(s), mk_char(s)) }
fn sh_pair_u64_char<T>(x: (u64, char), o: &mut Out<T>) { sh_u64(x.0, o); sh_char(x.1, o); }
fn mk_res_pair_f64_u64_String<T>(s: &mut Src<'_, T>) -> Result<(f64, u64), String> { if s.some() { Ok(mk_pair_f64_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_f64_u64_String<T>(x: Result<(f64, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_f64_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_f64_u64<T>(s: &mut Src<'_, T>) -> (f64, u64) { (mk_f64(s), mk_u64(s)) }
fn sh_pair_f64_u64<T>(x: (f64, u64), o: &mut Out<T>) { sh_f64(x.0, o); sh_u64(x.1, o); }
fn mk_f64<T>(s: &mut Src<'_, T>) -> f64 { s.next() as f64 + 0.5 }
fn sh_f64<T>(x: f64, o: &mut Out<T>) { o.say(x.to_bits()); }
fn mk_res_pair_u64_f64_String<T>(s: &mut Src<'_, T>) -> Result<(u64, f64), String> { if s.some() { Ok(mk_pair_u64_f64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_f64_String<T>(x: Result<(u64, f64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_f64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_f64<T>(s: &mut Src<'_, T>) -> (u64, f64) { (mk_u64(s), mk_f64(s)) }
fn sh_pair_u64_f64<T>(x: (u64, f64), o: &mut Out<T>) { sh_u64(x.0, o); sh_f64(x.1, o); }
fn mk_res_pair_unit_u64_String<T>(s: &mut Src<'_, T>) -> Result<((), u64), String> { if s.some() { Ok(mk_pair_unit_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_unit_u64_String<T>(x: Result<((), u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_unit_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_unit_u64<T>(s: &mut Src<'_, T>) -> ((), u64) { (mk_unit(s), mk_u64(s)) }
fn sh_pair_unit_u64<T>(x: ((), u64), o: &mut Out<T>) { sh_unit(x.0, o); sh_u64(x.1, o); }
fn mk_unit<T>(s: &mut Src<'_, T>) -> () { () }
fn sh_unit<T>(x: (), o: &mut Out<T>) { o.say("unit"); }
fn mk_res_pair_u64_unit_String<T>(s: &mut Src<'_, T>) -> Result<(u64, ()), String> { if s.some() { Ok(mk_pair_u64_unit(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_unit_String<T>(x: Result<(u64, ()), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_unit(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_unit<T>(s: &mut Src<'_, T>) -> (u64, ()) { (mk_u64(s), mk_unit(s)) }
fn sh_pair_u64_unit<T>(x: (u64, ()), o: &mut Out<T>) { sh_u64(x.0, o); sh_unit(x.1, o); }
fn mk_pair_arr_Copied_u64<T>(s: &mut Src<'_, T>) -> ([Copied; 2], u64) { (mk_arr_Copied(s), mk_u64(s)) }
fn sh_pair_arr_Copied_u64<T>(x: ([Copied; 2], u64), o: &mut Out<T>) { sh_arr_Copied(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Copied<T>(s: &mut Src<'_, T>) -> [Copied; 2] { [mk_Copied(s), mk_Copied(s)] }
fn sh_arr_Copied<T>(x: [Copied; 2], o: &mut Out<T>) { for y in x { sh_Copied(y, o) } }
fn mk_opt_opt_MutT<'a, T>(s: &mut Src<'a, T>) -> Option<Option<&'a mut T>> { if s.some() { Some(mk_opt_MutT(s)) } else { None } }
fn mk_opt_MutT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a mut T> { if s.some() { Some(mk_MutT(s)) } else { None } }
fn mk_MutT<'a, T>(s: &mut Src<'a, T>) -> &'a mut T { s.changed() }
fn mk_res_PathCow_String<T>(s: &mut Src<'_, T>) -> Result<std::borrow::Cow<'static, std::path::Path>, String> { if s.some() { Ok(mk_PathCow(s)) } else { Err(mk_String(s)) } }
fn sh_res_PathCow_String<T>(x: Result<std::borrow::Cow<'static, std::path::Path>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_PathCow(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_PathCow<T>(s: &mut Src<'_, T>) -> std::borrow::Cow<'static, std::path::Path> { std::path::PathBuf::from(long(s.next())).into() }
fn sh_PathCow<T>(x: std::borrow::Cow<'static, std::path::Path>, o: &mut Out<T>) { o.say(x.display()); }
fn mk_res_arr_u64_String<T>(s: &mut Src<'_, T>) -> Result<[u64; 2], String> { if s.some() { Ok(mk_arr_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_arr_u64_String<T>(x: Result<[u64; 2], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_arr_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_box_res_u64_String<T>(s: &mut Src<'_, T>) -> Box<Result<u64, String>> { Box::new(mk_res_u64_String(s)) }
fn sh_box_res_u64_String<T>(x: Box<Result<u64, String>>, o: &mut Out<T>) { sh_res_u64_String(*x, o); }
fn mk_bnd_res_u64_String<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Result<u64, String>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_res_u64_String(s)) } else { std::ops::Bound::Excluded(mk_res_u64_String(s)) } }
fn sh_bnd_res_u64_String<T>(x: std::ops::Bound<Result<u64, String>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_res_u64_String(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_res_u64_String(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_opt_bool_u64<T>(s: &mut Src<'_, T>) -> (Option<bool>, u64) { (mk_opt_bool(s), mk_u64(s)) }
fn sh_pair_opt_bool_u64<T>(x: (Option<bool>, u64), o: &mut Out<T>) { sh_opt_bool(x.0, o); sh_u64(x.1, o); }
fn mk_arr_opt_bool<T>(s: &mut Src<'_, T>) -> [Option<bool>; 2] { [mk_opt_bool(s), mk_opt_bool(s)] }
fn sh_arr_opt_bool<T>(x: [Option<bool>; 2], o: &mut Out<T>) { for y in x { sh_opt_bool(y, o) } }
fn mk_pair_u64_pair_bool_u64<T>(s: &mut Src<'_, T>) -> (u64, (bool, u64)) { (mk_u64(s), mk_pair_bool_u64(s)) }
fn sh_pair_u64_pair_bool_u64<T>(x: (u64, (bool, u64)), o: &mut Out<T>) { sh_u64(x.0, o); sh_pair_bool_u64(x.1, o); }
fn mk_arr_arr_bool<T>(s: &mut Src<'_, T>) -> [[bool; 2]; 2] { [mk_arr_bool(s), mk_arr_bool(s)] }
fn sh_arr_arr_bool<T>(x: [[bool; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_bool(y, o) } }
fn mk_pair_arr_char_u64<T>(s: &mut Src<'_, T>) -> ([char; 2], u64) { (mk_arr_char(s), mk_u64(s)) }
fn sh_pair_arr_char_u64<T>(x: ([char; 2], u64), o: &mut Out<T>) { sh_arr_char(x.0, o); sh_u64(x.1, o); }
fn mk_arr_char<T>(s: &mut Src<'_, T>) -> [char; 2] { [mk_char(s), mk_char(s)] }
fn sh_arr_char<T>(x: [char; 2], o: &mut Out<T>) { for y in x { sh_char(y, o) } }
fn mk_pair_vec_char_u64<T>(s: &mut Src<'_, T>) -> (Vec<char>, u64) { (mk_vec_char(s), mk_u64(s)) }
fn sh_pair_vec_char_u64<T>(x: (Vec<char>, u64), o: &mut Out<T>) { sh_vec_char(x.0, o); sh_u64(x.1, o); }
fn mk_vec_char<T>(s: &mut Src<'_, T>) -> Vec<char> { (0..s.count()).map(|_| mk_char(s)).collect() }
fn sh_vec_char<T>(x: Vec<char>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_char(y, o) } }
fn mk_pair_box_f64_u64<T>(s: &mut Src<'_, T>) -> (Box<f64>, u64) { (mk_box_f64(s), mk_u64(s)) }
fn sh_pair_box_f64_u64<T>(x: (Box<f64>, u64), o: &mut Out<T>) { sh_box_f64(x.0, o); sh_u64(x.1, o); }
fn mk_box_f64<T>(s: &mut Src<'_, T>) -> Box<f64> { Box::new(mk_f64(s)) }
fn sh_box_f64<T>(x: Box<f64>, o: &mut Out<T>) { sh_f64(*x, o); }
fn mk_pair_bnd_f64_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<f64>, u64) { (mk_bnd_f64(s), mk_u64(s)) }
fn sh_pair_bnd_f64_u64<T>(x: (std::ops::Bound<f64>, u64), o: &mut Out<T>) { sh_bnd_f64(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_f64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<f64> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_f64(s)) } else { std::ops::Bound::Excluded(mk_f64(s)) } }
fn sh_bnd_f64<T>(x: std::ops::Bound<f64>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_f64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_f64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_res_f64_String_u64<T>(s: &mut Src<'_, T>) -> (Result<f64, String>, u64) { (mk_res_f64_String(s), mk_u64(s)) }
fn sh_pair_res_f64_String_u64<T>(x: (Result<f64, String>, u64), o: &mut Out<T>) { sh_res_f64_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_f64_String<T>(s: &mut Src<'_, T>) -> Result<f64, String> { if s.some() { Ok(mk_f64(s)) } else { Err(mk_String(s)) } }
fn sh_res_f64_String<T>(x: Result<f64, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_f64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_pair_Ordering_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::cmp::Ordering, u64), String> { if s.some() { Ok(mk_pair_Ordering_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Ordering_u64_String<T>(x: Result<(std::cmp::Ordering, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Ordering_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Ordering_u64<T>(s: &mut Src<'_, T>) -> (std::cmp::Ordering, u64) { (mk_Ordering(s), mk_u64(s)) }
fn sh_pair_Ordering_u64<T>(x: (std::cmp::Ordering, u64), o: &mut Out<T>) { sh_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_Ordering<T>(s: &mut Src<'_, T>) -> std::cmp::Ordering { [std::cmp::Ordering::Less, std::cmp::Ordering::Equal, std::cmp::Ordering::Greater][s.next() as usize % 3] }
fn sh_Ordering<T>(x: std::cmp::Ordering, o: &mut Out<T>) { o.say(x as i8 + 1); }
fn mk_pair_arr_Tag_u64<T>(s: &mut Src<'_, T>) -> ([Tag<T>; 2], u64) { (mk_arr_Tag(s), mk_u64(s)) }
fn sh_pair_arr_Tag_u64<T>(x: ([Tag<T>; 2], u64), o: &mut Out<T>) { sh_arr_Tag(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Tag<T>(s: &mut Src<'_, T>) -> [Tag<T>; 2] { [mk_Tag(s), mk_Tag(s)] }
fn sh_arr_Tag<T>(x: [Tag<T>; 2], o: &mut Out<T>) { for y in x { sh_Tag(y, o) } }
fn mk_Tag<T>(s: &mut Src<'_, T>) -> Tag<T> { Tag::new(s.next()) }
fn sh_Tag<T>(x: Tag<T>, o: &mut Out<T>) { o.say(x.number()); }
fn mk_pair_opt_PathCow_u64<T>(s: &mut Src<'_, T>) -> (Option<std::borrow::Cow<'static, std::path::Path>>, u64) { (mk_opt_PathCow(s), mk_u64(s)) }
fn sh_pair_opt_PathCow_u64<T>(x: (Option<std::borrow::Cow<'static, std::path::Path>>, u64), o: &mut Out<T>) { sh_opt_PathCow(x.0, o); sh_u64(x.1, o); }
fn mk_opt_PathCow<T>(s: &mut Src<'_, T>) -> Option<std::borrow::Cow<'static, std::path::Path>> { if s.some() { Some(mk_PathCow(s)) } else { None } }
fn sh_opt_PathCow<T>(x: Option<std::borrow::Cow<'static, std::path::Path>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_PathCow(y, o) } None => o.say("none") } }
fn mk_pair_pair_u64_str_u64<'a, T>(s: &mut Src<'a, T>) -> ((u64, &'a str), u64) { (mk_pair_u64_str(s), mk_u64(s)) }
fn sh_pair_pair_u64_str_u64<T>(x: ((u64, &str), u64), o: &mut Out<T>) { sh_pair_u64_str(x.0, o); sh_u64(x.1, o); }
fn mk_pair_u64_str<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a str) { (mk_u64(s), mk_str(s)) }
fn sh_pair_u64_str<T>(x: (u64, &str), o: &mut Out<T>) { sh_u64(x.0, o); sh_str(x.1, o); }
fn mk_vec_T<T>(s: &mut Src<'_, T>) -> Vec<T> { (0..s.count()).map(|_| mk_T(s)).collect() }
fn sh_vec_T<T>(x: Vec<T>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_T(y, o) } }
fn mk_bnd_vec_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Vec<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_vec_u64(s)) } else { std::ops::Bound::Excluded(mk_vec_u64(s)) } }
fn sh_bnd_vec_u64<T>(x: std::ops::Bound<Vec<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_vec_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_vec_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_u64_box_bool<T>(s: &mut Src<'_, T>) -> (u64, Box<bool>) { (mk_u64(s), mk_box_bool(s)) }
fn sh_pair_u64_box_bool<T>(x: (u64, Box<bool>), o: &mut Out<T>) { sh_u64(x.0, o); sh_box_bool(x.1, o); }
fn mk_box_bool<T>(s: &mut Src<'_, T>) -> Box<bool> { Box::new(mk_bool(s)) }
fn sh_box_bool<T>(x: Box<bool>, o: &mut Out<T>) { sh_bool(*x, o); }
fn mk_pair_opt_unit_u64<T>(s: &mut Src<'_, T>) -> (Option<()>, u64) { (mk_opt_unit(s), mk_u64(s)) }
fn sh_pair_opt_unit_u64<T>(x: (Option<()>, u64), o: &mut Out<T>) { sh_opt_unit(x.0, o); sh_u64(x.1, o); }
fn mk_opt_unit<T>(s: &mut Src<'_, T>) -> Option<()> { if s.some() { Some(mk_unit(s)) } else { None } }
fn sh_opt_unit<T>(x: Option<()>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_unit(y, o) } None => o.say("none") } }
fn mk_res_pair_u64_Ordering_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::cmp::Ordering), String> { if s.some() { Ok(mk_pair_u64_Ordering(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Ordering_String<T>(x: Result<(u64, std::cmp::Ordering), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Ordering(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Ordering<T>(s: &mut Src<'_, T>) -> (u64, std::cmp::Ordering) { (mk_u64(s), mk_Ordering(s)) }
fn sh_pair_u64_Ordering<T>(x: (u64, std::cmp::Ordering), o: &mut Out<T>) { sh_u64(x.0, o); sh_Ordering(x.1, o); }
fn mk_pair_arr_Ordering_u64<T>(s: &mut Src<'_, T>) -> ([std::cmp::Ordering; 2], u64) { (mk_arr_Ordering(s), mk_u64(s)) }
fn sh_pair_arr_Ordering_u64<T>(x: ([std::cmp::Ordering; 2], u64), o: &mut Out<T>) { sh_arr_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Ordering<T>(s: &mut Src<'_, T>) -> [std::cmp::Ordering; 2] { [mk_Ordering(s), mk_Ordering(s)] }
fn sh_arr_Ordering<T>(x: [std::cmp::Ordering; 2], o: &mut Out<T>) { for y in x { sh_Ordering(y, o) } }
fn mk_pair_arr_Obj_u64<T>(s: &mut Src<'_, T>) -> ([Obj; 2], u64) { (mk_arr_Obj(s), mk_u64(s)) }
fn sh_pair_arr_Obj_u64<T>(x: ([Obj; 2], u64), o: &mut Out<T>) { sh_arr_Obj(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Obj<T>(s: &mut Src<'_, T>) -> [Obj; 2] { [mk_Obj(s), mk_Obj(s)] }
fn sh_arr_Obj<T>(x: [Obj; 2], o: &mut Out<T>) { for y in x { sh_Obj(y, o) } }
fn mk_pair_arr_PathCow_u64<T>(s: &mut Src<'_, T>) -> ([std::borrow::Cow<'static, std::path::Path>; 2], u64) { (mk_arr_PathCow(s), mk_u64(s)) }
fn sh_pair_arr_PathCow_u64<T>(x: ([std::borrow::Cow<'static, std::path::Path>; 2], u64), o: &mut Out<T>) { sh_arr_PathCow(x.0, o); sh_u64(x.1, o); }
fn mk_arr_PathCow<T>(s: &mut Src<'_, T>) -> [std::borrow::Cow<'static, std::path::Path>; 2] { [mk_PathCow(s), mk_PathCow(s)] }
fn sh_arr_PathCow<T>(x: [std::borrow::Cow<'static, std::path::Path>; 2], o: &mut Out<T>) { for y in x { sh_PathCow(y, o) } }
fn mk_pair_vec_PathCow_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::borrow::Cow<'static, std::path::Path>>, u64) { (mk_vec_PathCow(s), mk_u64(s)) }
fn sh_pair_vec_PathCow_u64<T>(x: (Vec<std::borrow::Cow<'static, std::path::Path>>, u64), o: &mut Out<T>) { sh_vec_PathCow(x.0, o); sh_u64(x.1, o); }
fn mk_vec_PathCow<T>(s: &mut Src<'_, T>) -> Vec<std::borrow::Cow<'static, std::path::Path>> { (0..s.count()).map(|_| mk_PathCow(s)).collect() }
fn sh_vec_PathCow<T>(x: Vec<std::borrow::Cow<'static, std::path::Path>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_PathCow(y, o) } }
fn mk_pair_box_PathCow_u64<T>(s: &mut Src<'_, T>) -> (Box<std::borrow::Cow<'static, std::path::Path>>, u64) { (mk_box_PathCow(s), mk_u64(s)) }
fn sh_pair_box_PathCow_u64<T>(x: (Box<std::borrow::Cow<'static, std::path::Path>>, u64), o: &mut Out<T>) { sh_box_PathCow(x.0, o); sh_u64(x.1, o); }
fn mk_box_PathCow<T>(s: &mut Src<'_, T>) -> Box<std::borrow::Cow<'static, std::path::Path>> { Box::new(mk_PathCow(s)) }
fn sh_box_PathCow<T>(x: Box<std::borrow::Cow<'static, std::path::Path>>, o: &mut Out<T>) { sh_PathCow(*x, o); }
fn mk_pair_bnd_PathCow_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::borrow::Cow<'static, std::path::Path>>, u64) { (mk_bnd_PathCow(s), mk_u64(s)) }
fn sh_pair_bnd_PathCow_u64<T>(x: (std::ops::Bound<std::borrow::Cow<'static, std::path::Path>>, u64), o: &mut Out<T>) { sh_bnd_PathCow(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_PathCow<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::borrow::Cow<'static, std::path::Path>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_PathCow(s)) } else { std::ops::Bound::Excluded(mk_PathCow(s)) } }
fn sh_bnd_PathCow<T>(x: std::ops::Bound<std::borrow::Cow<'static, std::path::Path>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_PathCow(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_PathCow(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Shelf_u64<T>(s: &mut Src<'_, T>) -> ([Shelf<T>; 2], u64) { (mk_arr_Shelf(s), mk_u64(s)) }
fn sh_pair_arr_Shelf_u64<T>(x: ([Shelf<T>; 2], u64), o: &mut Out<T>) { sh_arr_Shelf(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Shelf<T>(s: &mut Src<'_, T>) -> [Shelf<T>; 2] { [mk_Shelf(s), mk_Shelf(s)] }
fn sh_arr_Shelf<T>(x: [Shelf<T>; 2], o: &mut Out<T>) { for y in x { sh_Shelf(y, o) } }
fn mk_Shelf<T>(s: &mut Src<'_, T>) -> Shelf<T> { Rack((0..s.count()).map(|_| s.value()).collect()) }
fn sh_Shelf<T>(x: Shelf<T>, o: &mut Out<T>) { o.say(x.0.len()); for y in x.0 { o.say("T"); o.values.push(y); } }
fn mk_pair_opt_Steps_u64<T>(s: &mut Src<'_, T>) -> (Option<impl Iterator<Item = u64> + use<T>>, u64) { (mk_opt_Steps(s), mk_u64(s)) }
fn sh_pair_opt_Steps_u64<T>(x: (Option<impl Iterator<Item = u64>>, u64), o: &mut Out<T>) { sh_opt_Steps(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Steps<T>(s: &mut Src<'_, T>) -> Option<impl Iterator<Item = u64> + use<T>> { if s.some() { Some(mk_Steps(s)) } else { None } }
fn sh_opt_Steps<T>(x: Option<impl Iterator<Item = u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Steps(y, o) } None => o.say("none") } }
fn mk_Steps<T>(s: &mut Src<'_, T>) -> impl Iterator<Item = u64> + use<T> { steps(s.next()) }
fn sh_Steps<T>(x: impl Iterator<Item = u64>, o: &mut Out<T>) { for y in x { o.say(y); } }
fn mk_opt_pair_Steps_u64<T>(s: &mut Src<'_, T>) -> Option<(impl Iterator<Item = u64> + use<T>, u64)> { if s.some() { Some(mk_pair_Steps_u64(s)) } else { None } }
fn sh_opt_pair_Steps_u64<T>(x: Option<(impl Iterator<Item = u64>, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_Steps_u64(y, o) } None => o.say("none") } }
fn mk_pair_Steps_u64<T>(s: &mut Src<'_, T>) -> (impl Iterator<Item = u64> + use<T>, u64) { (mk_Steps(s), mk_u64(s)) }
fn sh_pair_Steps_u64<T>(x: (impl Iterator<Item = u64>, u64), o: &mut Out<T>) { sh_Steps(x.0, o); sh_u64(x.1, o); }
fn mk_opt_pair_str_u64<'a, T>(s: &mut Src<'a, T>) -> Option<(&'a str, u64)> { if s.some() { Some(mk_pair_str_u64(s)) } else { None } }
fn sh_opt_pair_str_u64<T>(x: Option<(&str, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_str_u64(y, o) } None => o.say("none") } }
fn mk_pair_str_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a str, u64) { (mk_str(s), mk_u64(s)) }
fn sh_pair_str_u64<T>(x: (&str, u64), o: &mut Out<T>) { sh_str(x.0, o); sh_u64(x.1, o); }
fn mk_pair_vec_str_u64<'a, T>(s: &mut Src<'a, T>) -> (Vec<&'a str>, u64) { (mk_vec_str(s), mk_u64(s)) }
fn sh_pair_vec_str_u64<T>(x: (Vec<&str>, u64), o: &mut Out<T>) { sh_vec_str(x.0, o); sh_u64(x.1, o); }
fn mk_vec_str<'a, T>(s: &mut Src<'a, T>) -> Vec<&'a str> { (0..s.count()).map(|_| mk_str(s)).collect() }
fn sh_vec_str<T>(x: Vec<&str>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_str(y, o) } }
fn mk_pair_opt_SliceU64_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a [u64]>, u64) { (mk_opt_SliceU64(s), mk_u64(s)) }
fn sh_pair_opt_SliceU64_u64<T>(x: (Option<&[u64]>, u64), o: &mut Out<T>) { sh_opt_SliceU64(x.0, o); sh_u64(x.1, o); }
fn mk_opt_SliceU64<'a, T>(s: &mut Src<'a, T>) -> Option<&'a [u64]> { if s.some() { Some(mk_SliceU64(s)) } else { None } }
fn sh_opt_SliceU64<T>(x: Option<&[u64]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_SliceU64(y, o) } None => o.say("none") } }
fn mk_opt_pair_SliceU64_u64<'a, T>(s: &mut Src<'a, T>) -> Option<(&'a [u64], u64)> { if s.some() { Some(mk_pair_SliceU64_u64(s)) } else { None } }
fn sh_opt_pair_SliceU64_u64<T>(x: Option<(&[u64], u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_SliceU64_u64(y, o) } None => o.say("none") } }
fn mk_pair_SliceU64_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a [u64], u64) { (mk_SliceU64(s), mk_u64(s)) }
fn sh_pair_SliceU64_u64<T>(x: (&[u64], u64), o: &mut Out<T>) { sh_SliceU64(x.0, o); sh_u64(x.1, o); }
fn mk_opt_pair_u64_SliceU64<'a, T>(s: &mut Src<'a, T>) -> Option<(u64, &'a [u64])> { if s.some() { Some(mk_pair_u64_SliceU64(s)) } else { None } }
fn sh_opt_pair_u64_SliceU64<T>(x: Option<(u64, &[u64])>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_u64_SliceU64(y, o) } None => o.say("none") } }
fn mk_pair_u64_SliceU64<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a [u64]) { (mk_u64(s), mk_SliceU64(s)) }
fn sh_pair_u64_SliceU64<T>(x: (u64, &[u64]), o: &mut Out<T>) { sh_u64(x.0, o); sh_SliceU64(x.1, o); }
fn mk_opt_res_SliceU64_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a [u64], String>> { if s.some() { Some(mk_res_SliceU64_String(s)) } else { None } }
fn sh_opt_res_SliceU64_String<T>(x: Option<Result<&[u64], String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_SliceU64_String(y, o) } None => o.say("none") } }
fn mk_res_SliceU64_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a [u64], String> { if s.some() { Ok(mk_SliceU64(s)) } else { Err(mk_String(s)) } }
fn sh_res_SliceU64_String<T>(x: Result<&[u64], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_SliceU64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Spans_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a [std::ops::Range<u64>]>, u64) { (mk_opt_Spans(s), mk_u64(s)) }
fn sh_pair_opt_Spans_u64<T>(x: (Option<&[std::ops::Range<u64>]>, u64), o: &mut Out<T>) { sh_opt_Spans(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Spans<'a, T>(s: &mut Src<'a, T>) -> Option<&'a [std::ops::Range<u64>]> { if s.some() { Some(mk_Spans(s)) } else { None } }
fn sh_opt_Spans<T>(x: Option<&[std::ops::Range<u64>]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Spans(y, o) } None => o.say("none") } }
fn mk_Spans<'a, T>(s: &mut Src<'a, T>) -> &'a [std::ops::Range<u64>] { { let all: Vec<_> = (0..s.count()).map(|_| { let a = s.next(); a..s.next() }).collect(); keep(Vec::leak(all)) } }
fn sh_Spans<T>(x: &[std::ops::Range<u64>], o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y.start); o.say(y.end); } }
fn mk_pair_u64_pair_Spans_u64<'a, T>(s: &mut Src<'a, T>) -> (u64, (&'a [std::ops::Range<u64>], u64)) { (mk_u64(s), mk_pair_Spans_u64(s)) }
fn sh_pair_u64_pair_Spans_u64<T>(x: (u64, (&[std::ops::Range<u64>], u64)), o: &mut Out<T>) { sh_u64(x.0, o); sh_pair_Spans_u64(x.1, o); }
fn mk_pair_Spans_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a [std::ops::Range<u64>], u64) { (mk_Spans(s), mk_u64(s)) }
fn sh_pair_Spans_u64<T>(x: (&[std::ops::Range<u64>], u64), o: &mut Out<T>) { sh_Spans(x.0, o); sh_u64(x.1, o); }
fn mk_pair_opt_RefT_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a T>, u64) { (mk_opt_RefT(s), mk_u64(s)) }
fn sh_pair_opt_RefT_u64<T: Clone>(x: (Option<&T>, u64), o: &mut Out<T>) { sh_opt_RefT(x.0, o); sh_u64(x.1, o); }
fn mk_opt_RefT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a T> { if s.some() { Some(mk_RefT(s)) } else { None } }
fn sh_opt_RefT<T: Clone>(x: Option<&T>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_RefT(y, o) } None => o.say("none") } }
fn mk_opt_pair_RefT_u64<'a, T>(s: &mut Src<'a, T>) -> Option<(&'a T, u64)> { if s.some() { Some(mk_pair_RefT_u64(s)) } else { None } }
fn sh_opt_pair_RefT_u64<T: Clone>(x: Option<(&T, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_RefT_u64(y, o) } None => o.say("none") } }
fn mk_pair_RefT_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a T, u64) { (mk_RefT(s), mk_u64(s)) }
fn sh_pair_RefT_u64<T: Clone>(x: (&T, u64), o: &mut Out<T>) { sh_RefT(x.0, o); sh_u64(x.1, o); }
fn mk_opt_pair_u64_RefT<'a, T>(s: &mut Src<'a, T>) -> Option<(u64, &'a T)> { if s.some() { Some(mk_pair_u64_RefT(s)) } else { None } }
fn sh_opt_pair_u64_RefT<T: Clone>(x: Option<(u64, &T)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_u64_RefT(y, o) } None => o.say("none") } }
fn mk_pair_u64_RefT<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a T) { (mk_u64(s), mk_RefT(s)) }
fn sh_pair_u64_RefT<T: Clone>(x: (u64, &T), o: &mut Out<T>) { sh_u64(x.0, o); sh_RefT(x.1, o); }
fn mk_pair_opt_SliceT_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a [T]>, u64) { (mk_opt_SliceT(s), mk_u64(s)) }
fn sh_pair_opt_SliceT_u64<T: Clone>(x: (Option<&[T]>, u64), o: &mut Out<T>) { sh_opt_SliceT(x.0, o); sh_u64(x.1, o); }
fn mk_opt_SliceT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a [T]> { if s.some() { Some(mk_SliceT(s)) } else { None } }
fn sh_opt_SliceT<T: Clone>(x: Option<&[T]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_SliceT(y, o) } None => o.say("none") } }
fn mk_SliceT<'a, T>(s: &mut Src<'a, T>) -> &'a [T] { s.lent_all() }
fn sh_SliceT<T: Clone>(x: &[T], o: &mut Out<T>) { o.say(x.len()); for y in x { o.say("T"); o.values.push(y.clone()); } }
fn mk_pair_u64_pair_SliceT_u64<'a, T>(s: &mut Src<'a, T>) -> (u64, (&'a [T], u64)) { (mk_u64(s), mk_pair_SliceT_u64(s)) }
fn sh_pair_u64_pair_SliceT_u64<T: Clone>(x: (u64, (&[T], u64)), o: &mut Out<T>) { sh_u64(x.0, o); sh_pair_SliceT_u64(x.1, o); }
fn mk_pair_SliceT_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a [T], u64) { (mk_SliceT(s), mk_u64(s)) }
fn sh_pair_SliceT_u64<T: Clone>(x: (&[T], u64), o: &mut Out<T>) { sh_SliceT(x.0, o); sh_u64(x.1, o); }
fn mk_pair_pair_u64_SliceT_u64<'a, T>(s: &mut Src<'a, T>) -> ((u64, &'a [T]), u64) { (mk_pair_u64_SliceT(s), mk_u64(s)) }
fn sh_pair_pair_u64_SliceT_u64<T: Clone>(x: ((u64, &[T]), u64), o: &mut Out<T>) { sh_pair_u64_SliceT(x.0, o); sh_u64(x.1, o); }
fn mk_pair_u64_SliceT<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a [T]) { (mk_u64(s), mk_SliceT(s)) }
fn sh_pair_u64_SliceT<T: Clone>(x: (u64, &[T]), o: &mut Out<T>) { sh_u64(x.0, o); sh_SliceT(x.1, o); }
fn mk_arr_pair_Strip_u64<'a, T>(s: &mut Src<'a, T>) -> [(&'a Row<T>, u64); 2] { [mk_pair_Strip_u64(s), mk_pair_Strip_u64(s)] }
fn sh_arr_pair_Strip_u64<T: Clone>(x: [(&Row<T>, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_Strip_u64(y, o) } }
fn mk_pair_Strip_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a Row<T>, u64) { (mk_Strip(s), mk_u64(s)) }
fn sh_pair_Strip_u64<T: Clone>(x: (&Row<T>, u64), o: &mut Out<T>) { sh_Strip(x.0, o); sh_u64(x.1, o); }
fn mk_Strip<'a, T>(s: &mut Src<'a, T>) -> &'a Row<T> { row(s.lent_all()) }
fn sh_Strip<T: Clone>(x: &Row<T>, o: &mut Out<T>) { o.say(x.0.len()); for y in &x.0 { o.say("T"); o.values.push(y.clone()); } }
fn mk_arr_pair_u64_Strip<'a, T>(s: &mut Src<'a, T>) -> [(u64, &'a Row<T>); 2] { [mk_pair_u64_Strip(s), mk_pair_u64_Strip(s)] }
fn sh_arr_pair_u64_Strip<T: Clone>(x: [(u64, &Row<T>); 2], o: &mut Out<T>) { for y in x { sh_pair_u64_Strip(y, o) } }
fn mk_pair_u64_Strip<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a Row<T>) { (mk_u64(s), mk_Strip(s)) }
fn sh_pair_u64_Strip<T: Clone>(x: (u64, &Row<T>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Strip(x.1, o); }
fn mk_pair_u64_pair_RefObj_u64<'a, T>(s: &mut Src<'a, T>) -> (u64, (&'a Obj, u64)) { (mk_u64(s), mk_pair_RefObj_u64(s)) }
fn sh_pair_u64_pair_RefObj_u64<T>(x: (u64, (&Obj, u64)), o: &mut Out<T>) { sh_u64(x.0, o); sh_pair_RefObj_u64(x.1, o); }
fn mk_pair_RefObj_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a Obj, u64) { (mk_RefObj(s), mk_u64(s)) }
fn sh_pair_RefObj_u64<T>(x: (&Obj, u64), o: &mut Out<T>) { sh_RefObj(x.0, o); sh_u64(x.1, o); }
fn mk_RefObj<'a, T>(s: &mut Src<'a, T>) -> &'a Obj { keep(Box::leak(Box::new(Obj::new(s.next())))) }
fn sh_RefObj<T>(x: &Obj, o: &mut Out<T>) { o.say(x.name()); }
fn mk_arr_pair_u64_RefObj<'a, T>(s: &mut Src<'a, T>) -> [(u64, &'a Obj); 2] { [mk_pair_u64_RefObj(s), mk_pair_u64_RefObj(s)] }
fn sh_arr_pair_u64_RefObj<T>(x: [(u64, &Obj); 2], o: &mut Out<T>) { for y in x { sh_pair_u64_RefObj(y, o) } }
fn mk_pair_u64_RefObj<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a Obj) { (mk_u64(s), mk_RefObj(s)) }
fn sh_pair_u64_RefObj<T>(x: (u64, &Obj), o: &mut Out<T>) { sh_u64(x.0, o); sh_RefObj(x.1, o); }
fn mk_opt_pair_MutT_u64<'a, T>(s: &mut Src<'a, T>) -> Option<(&'a mut T, u64)> { if s.some() { Some(mk_pair_MutT_u64(s)) } else { None } }
fn mk_pair_MutT_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a mut T, u64) { (mk_MutT(s), mk_u64(s)) }
fn mk_pair_pair_u64_MutT_u64<'a, T>(s: &mut Src<'a, T>) -> ((u64, &'a mut T), u64) { (mk_pair_u64_MutT(s), mk_u64(s)) }
fn mk_pair_u64_MutT<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a mut T) { (mk_u64(s), mk_MutT(s)) }
fn mk_arr_pair_MutObj_u64<'a, T>(s: &mut Src<'a, T>) -> [(&'a mut Obj, u64); 2] { [mk_pair_MutObj_u64(s), mk_pair_MutObj_u64(s)] }
fn mk_pair_MutObj_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a mut Obj, u64) { (mk_MutObj(s), mk_u64(s)) }
fn mk_MutObj<'a, T>(s: &mut Src<'a, T>) -> &'a mut Obj { keep(Box::leak(Box::new(Obj::new(s.next())))) }
fn mk_pair_u64_Spans<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a [std::ops::Range<u64>]) { (mk_u64(s), mk_Spans(s)) }
fn sh_pair_u64_Spans<T>(x: (u64, &[std::ops::Range<u64>]), o: &mut Out<T>) { sh_u64(x.0, o); sh_Spans(x.1, o); }
fn mk_opt_Strip<'a, T>(s: &mut Src<'a, T>) -> Option<&'a Row<T>> { if s.some() { Some(mk_Strip(s)) } else { None } }
fn sh_opt_Strip<T: Clone>(x: Option<&Row<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Strip(y, o) } None => o.say("none") } }
fn mk_opt_RefObj<'a, T>(s: &mut Src<'a, T>) -> Option<&'a Obj> { if s.some() { Some(mk_RefObj(s)) } else { None } }
fn sh_opt_RefObj<T>(x: Option<&Obj>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_RefObj(y, o) } None => o.say("none") } }
fn mk_opt_opt_u64<T>(s: &mut Src<'_, T>) -> Option<Option<u64>> { if s.some() { Some(mk_opt_u64(s)) } else { None } }
fn sh_opt_opt_u64<T>(x: Option<Option<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_u64(y, o) } None => o.say("none") } }
fn mk_opt_opt_bool<T>(s: &mut Src<'_, T>) -> Option<Option<bool>> { if s.some() { Some(mk_opt_bool(s)) } else { None } }
fn sh_opt_opt_bool<T>(x: Option<Option<bool>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_bool(y, o) } None => o.say("none") } }
fn mk_vec_pair_bool_u64<T>(s: &mut Src<'_, T>) -> Vec<(bool, u64)> { (0..s.count()).map(|_| mk_pair_bool_u64(s)).collect() }
fn sh_vec_pair_bool_u64<T>(x: Vec<(bool, u64)>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_pair_bool_u64(y, o) } }
fn mk_box_pair_bool_u64<T>(s: &mut Src<'_, T>) -> Box<(bool, u64)> { Box::new(mk_pair_bool_u64(s)) }
fn sh_box_pair_bool_u64<T>(x: Box<(bool, u64)>, o: &mut Out<T>) { sh_pair_bool_u64(*x, o); }
fn mk_bnd_pair_bool_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<(bool, u64)> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_pair_bool_u64(s)) } else { std::ops::Bound::Excluded(mk_pair_bool_u64(s)) } }
fn sh_bnd_pair_bool_u64<T>(x: std::ops::Bound<(bool, u64)>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_pair_bool_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_pair_bool_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_u64_vec_bool<T>(s: &mut Src<'_, T>) -> (u64, Vec<bool>) { (mk_u64(s), mk_vec_bool(s)) }
fn sh_pair_u64_vec_bool<T>(x: (u64, Vec<bool>), o: &mut Out<T>) { sh_u64(x.0, o); sh_vec_bool(x.1, o); }
fn mk_vec_bool<T>(s: &mut Src<'_, T>) -> Vec<bool> { (0..s.count()).map(|_| mk_bool(s)).collect() }
fn sh_vec_bool<T>(x: Vec<bool>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_bool(y, o) } }
fn mk_pair_u64_bnd_bool<T>(s: &mut Src<'_, T>) -> (u64, std::ops::Bound<bool>) { (mk_u64(s), mk_bnd_bool(s)) }
fn sh_pair_u64_bnd_bool<T>(x: (u64, std::ops::Bound<bool>), o: &mut Out<T>) { sh_u64(x.0, o); sh_bnd_bool(x.1, o); }
fn mk_bnd_bool<T>(s: &mut Src<'_, T>) -> std::ops::Bound<bool> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_bool(s)) } else { std::ops::Bound::Excluded(mk_bool(s)) } }
fn sh_bnd_bool<T>(x: std::ops::Bound<bool>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_bool(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_bool(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_unit_u64<T>(s: &mut Src<'_, T>) -> ([(); 2], u64) { (mk_arr_unit(s), mk_u64(s)) }
fn sh_pair_arr_unit_u64<T>(x: ([(); 2], u64), o: &mut Out<T>) { sh_arr_unit(x.0, o); sh_u64(x.1, o); }
fn mk_arr_unit<T>(s: &mut Src<'_, T>) -> [(); 2] { [mk_unit(s), mk_unit(s)] }
fn sh_arr_unit<T>(x: [(); 2], o: &mut Out<T>) { for y in x { sh_unit(y, o) } }
fn mk_pair_res_unit_String_u64<T>(s: &mut Src<'_, T>) -> (Result<(), String>, u64) { (mk_res_unit_String(s), mk_u64(s)) }
fn sh_pair_res_unit_String_u64<T>(x: (Result<(), String>, u64), o: &mut Out<T>) { sh_res_unit_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_unit_String<T>(s: &mut Src<'_, T>) -> Result<(), String> { if s.some() { Ok(mk_unit(s)) } else { Err(mk_String(s)) } }
fn sh_res_unit_String<T>(x: Result<(), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_unit(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Ordering_u64<T>(s: &mut Src<'_, T>) -> (Option<std::cmp::Ordering>, u64) { (mk_opt_Ordering(s), mk_u64(s)) }
fn sh_pair_opt_Ordering_u64<T>(x: (Option<std::cmp::Ordering>, u64), o: &mut Out<T>) { sh_opt_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Ordering<T>(s: &mut Src<'_, T>) -> Option<std::cmp::Ordering> { if s.some() { Some(mk_Ordering(s)) } else { None } }
fn sh_opt_Ordering<T>(x: Option<std::cmp::Ordering>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Ordering(y, o) } None => o.say("none") } }
fn mk_pair_res_Ordering_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::cmp::Ordering, String>, u64) { (mk_res_Ordering_String(s), mk_u64(s)) }
fn sh_pair_res_Ordering_String_u64<T>(x: (Result<std::cmp::Ordering, String>, u64), o: &mut Out<T>) { sh_res_Ordering_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Ordering_String<T>(s: &mut Src<'_, T>) -> Result<std::cmp::Ordering, String> { if s.some() { Ok(mk_Ordering(s)) } else { Err(mk_String(s)) } }
fn sh_res_Ordering_String<T>(x: Result<std::cmp::Ordering, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Ordering(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Duration_u64<T>(s: &mut Src<'_, T>) -> (Option<std::time::Duration>, u64) { (mk_opt_Duration(s), mk_u64(s)) }
fn sh_pair_opt_Duration_u64<T>(x: (Option<std::time::Duration>, u64), o: &mut Out<T>) { sh_opt_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Duration<T>(s: &mut Src<'_, T>) -> Option<std::time::Duration> { if s.some() { Some(mk_Duration(s)) } else { None } }
fn sh_opt_Duration<T>(x: Option<std::time::Duration>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Duration(y, o) } None => o.say("none") } }
fn mk_Duration<T>(s: &mut Src<'_, T>) -> std::time::Duration { std::time::Duration::from_nanos(s.next()) }
fn sh_Duration<T>(x: std::time::Duration, o: &mut Out<T>) { o.say(x.as_nanos()); }
fn mk_res_pair_Duration_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::time::Duration, u64), String> { if s.some() { Ok(mk_pair_Duration_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Duration_u64_String<T>(x: Result<(std::time::Duration, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Duration_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Duration_u64<T>(s: &mut Src<'_, T>) -> (std::time::Duration, u64) { (mk_Duration(s), mk_u64(s)) }
fn sh_pair_Duration_u64<T>(x: (std::time::Duration, u64), o: &mut Out<T>) { sh_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Duration_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::time::Duration), String> { if s.some() { Ok(mk_pair_u64_Duration(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Duration_String<T>(x: Result<(u64, std::time::Duration), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Duration(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Duration<T>(s: &mut Src<'_, T>) -> (u64, std::time::Duration) { (mk_u64(s), mk_Duration(s)) }
fn sh_pair_u64_Duration<T>(x: (u64, std::time::Duration), o: &mut Out<T>) { sh_u64(x.0, o); sh_Duration(x.1, o); }
fn mk_pair_res_Duration_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::time::Duration, String>, u64) { (mk_res_Duration_String(s), mk_u64(s)) }
fn sh_pair_res_Duration_String_u64<T>(x: (Result<std::time::Duration, String>, u64), o: &mut Out<T>) { sh_res_Duration_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Duration_String<T>(s: &mut Src<'_, T>) -> Result<std::time::Duration, String> { if s.some() { Ok(mk_Duration(s)) } else { Err(mk_String(s)) } }
fn sh_res_Duration_String<T>(x: Result<std::time::Duration, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Duration(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_pair_String_u64<T>(s: &mut Src<'_, T>) -> Option<(String, u64)> { if s.some() { Some(mk_pair_String_u64(s)) } else { None } }
fn sh_opt_pair_String_u64<T>(x: Option<(String, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_String_u64(y, o) } None => o.say("none") } }
fn mk_pair_String_u64<T>(s: &mut Src<'_, T>) -> (String, u64) { (mk_String(s), mk_u64(s)) }
fn sh_pair_String_u64<T>(x: (String, u64), o: &mut Out<T>) { sh_String(x.0, o); sh_u64(x.1, o); }
fn mk_pair_opt_VecU64_u64<T>(s: &mut Src<'_, T>) -> (Option<Vec<u64>>, u64) { (mk_opt_VecU64(s), mk_u64(s)) }
fn sh_pair_opt_VecU64_u64<T>(x: (Option<Vec<u64>>, u64), o: &mut Out<T>) { sh_opt_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_opt_VecU64<T>(s: &mut Src<'_, T>) -> Option<Vec<u64>> { if s.some() { Some(mk_VecU64(s)) } else { None } }
fn sh_opt_VecU64<T>(x: Option<Vec<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_VecU64(y, o) } None => o.say("none") } }
fn mk_res_pair_VecU64_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Vec<u64>, u64), String> { if s.some() { Ok(mk_pair_VecU64_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_VecU64_u64_String<T>(x: Result<(Vec<u64>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_VecU64_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_VecU64_u64<T>(s: &mut Src<'_, T>) -> (Vec<u64>, u64) { (mk_VecU64(s), mk_u64(s)) }
fn sh_pair_VecU64_u64<T>(x: (Vec<u64>, u64), o: &mut Out<T>) { sh_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_VecU64_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Vec<u64>), String> { if s.some() { Ok(mk_pair_u64_VecU64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_VecU64_String<T>(x: Result<(u64, Vec<u64>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_VecU64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_VecU64<T>(s: &mut Src<'_, T>) -> (u64, Vec<u64>) { (mk_u64(s), mk_VecU64(s)) }
fn sh_pair_u64_VecU64<T>(x: (u64, Vec<u64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_VecU64(x.1, o); }
fn mk_pair_res_VecU64_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Vec<u64>, String>, u64) { (mk_res_VecU64_String(s), mk_u64(s)) }
fn sh_pair_res_VecU64_String_u64<T>(x: (Result<Vec<u64>, String>, u64), o: &mut Out<T>) { sh_res_VecU64_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_VecU64_String<T>(s: &mut Src<'_, T>) -> Result<Vec<u64>, String> { if s.some() { Ok(mk_VecU64(s)) } else { Err(mk_String(s)) } }
fn sh_res_VecU64_String<T>(x: Result<Vec<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_VecU64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_VecString_u64<T>(s: &mut Src<'_, T>) -> (Option<Vec<String>>, u64) { (mk_opt_VecString(s), mk_u64(s)) }
fn sh_pair_opt_VecString_u64<T>(x: (Option<Vec<String>>, u64), o: &mut Out<T>) { sh_opt_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_opt_VecString<T>(s: &mut Src<'_, T>) -> Option<Vec<String>> { if s.some() { Some(mk_VecString(s)) } else { None } }
fn sh_opt_VecString<T>(x: Option<Vec<String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_VecString(y, o) } None => o.say("none") } }
fn mk_res_pair_VecString_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Vec<String>, u64), String> { if s.some() { Ok(mk_pair_VecString_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_VecString_u64_String<T>(x: Result<(Vec<String>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_VecString_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_VecString_u64<T>(s: &mut Src<'_, T>) -> (Vec<String>, u64) { (mk_VecString(s), mk_u64(s)) }
fn sh_pair_VecString_u64<T>(x: (Vec<String>, u64), o: &mut Out<T>) { sh_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_pair_res_VecString_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Vec<String>, String>, u64) { (mk_res_VecString_String(s), mk_u64(s)) }
fn sh_pair_res_VecString_String_u64<T>(x: (Result<Vec<String>, String>, u64), o: &mut Out<T>) { sh_res_VecString_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_VecString_String<T>(s: &mut Src<'_, T>) -> Result<Vec<String>, String> { if s.some() { Ok(mk_VecString(s)) } else { Err(mk_String(s)) } }
fn sh_res_VecString_String<T>(x: Result<Vec<String>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_VecString(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_ArcNums_u64<T>(s: &mut Src<'_, T>) -> (Option<std::sync::Arc<Vec<u64>>>, u64) { (mk_opt_ArcNums(s), mk_u64(s)) }
fn sh_pair_opt_ArcNums_u64<T>(x: (Option<std::sync::Arc<Vec<u64>>>, u64), o: &mut Out<T>) { sh_opt_ArcNums(x.0, o); sh_u64(x.1, o); }
fn mk_opt_ArcNums<T>(s: &mut Src<'_, T>) -> Option<std::sync::Arc<Vec<u64>>> { if s.some() { Some(mk_ArcNums(s)) } else { None } }
fn sh_opt_ArcNums<T>(x: Option<std::sync::Arc<Vec<u64>>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_ArcNums(y, o) } None => o.say("none") } }
fn mk_ArcNums<T>(s: &mut Src<'_, T>) -> std::sync::Arc<Vec<u64>> { std::sync::Arc::new((0..s.count()).map(|_| s.next()).collect()) }
fn sh_ArcNums<T>(x: std::sync::Arc<Vec<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x.iter() { o.say(y); } }
fn mk_res_pair_ArcNums_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::sync::Arc<Vec<u64>>, u64), String> { if s.some() { Ok(mk_pair_ArcNums_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_ArcNums_u64_String<T>(x: Result<(std::sync::Arc<Vec<u64>>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_ArcNums_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_ArcNums_u64<T>(s: &mut Src<'_, T>) -> (std::sync::Arc<Vec<u64>>, u64) { (mk_ArcNums(s), mk_u64(s)) }
fn sh_pair_ArcNums_u64<T>(x: (std::sync::Arc<Vec<u64>>, u64), o: &mut Out<T>) { sh_ArcNums(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_ArcNums_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::sync::Arc<Vec<u64>>), String> { if s.some() { Ok(mk_pair_u64_ArcNums(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_ArcNums_String<T>(x: Result<(u64, std::sync::Arc<Vec<u64>>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_ArcNums(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_ArcNums<T>(s: &mut Src<'_, T>) -> (u64, std::sync::Arc<Vec<u64>>) { (mk_u64(s), mk_ArcNums(s)) }
fn sh_pair_u64_ArcNums<T>(x: (u64, std::sync::Arc<Vec<u64>>), o: &mut Out<T>) { sh_u64(x.0, o); sh_ArcNums(x.1, o); }
fn mk_pair_res_ArcNums_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::sync::Arc<Vec<u64>>, String>, u64) { (mk_res_ArcNums_String(s), mk_u64(s)) }
fn sh_pair_res_ArcNums_String_u64<T>(x: (Result<std::sync::Arc<Vec<u64>>, String>, u64), o: &mut Out<T>) { sh_res_ArcNums_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_ArcNums_String<T>(s: &mut Src<'_, T>) -> Result<std::sync::Arc<Vec<u64>>, String> { if s.some() { Ok(mk_ArcNums(s)) } else { Err(mk_String(s)) } }
fn sh_res_ArcNums_String<T>(x: Result<std::sync::Arc<Vec<u64>>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_ArcNums(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Keyed_u64<T>(s: &mut Src<'_, T>) -> (Option<std::collections::BTreeMap<[u8; 2], u64>>, u64) { (mk_opt_Keyed(s), mk_u64(s)) }
fn sh_pair_opt_Keyed_u64<T>(x: (Option<std::collections::BTreeMap<[u8; 2], u64>>, u64), o: &mut Out<T>) { sh_opt_Keyed(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Keyed<T>(s: &mut Src<'_, T>) -> Option<std::collections::BTreeMap<[u8; 2], u64>> { if s.some() { Some(mk_Keyed(s)) } else { None } }
fn sh_opt_Keyed<T>(x: Option<std::collections::BTreeMap<[u8; 2], u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Keyed(y, o) } None => o.say("none") } }
fn mk_Keyed<T>(s: &mut Src<'_, T>) -> std::collections::BTreeMap<[u8; 2], u64> { (0..s.count()).map(|_| { let n = s.next(); ([(n >> 8) as u8, n as u8], n) }).collect() }
fn sh_Keyed<T>(x: std::collections::BTreeMap<[u8; 2], u64>, o: &mut Out<T>) { o.say(x.len()); for (k, y) in x { o.say(k[0]); o.say(k[1]); o.say(y); } }
fn mk_res_pair_Keyed_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String> { if s.some() { Ok(mk_pair_Keyed_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Keyed_u64_String<T>(x: Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Keyed_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Keyed_u64<T>(s: &mut Src<'_, T>) -> (std::collections::BTreeMap<[u8; 2], u64>, u64) { (mk_Keyed(s), mk_u64(s)) }
fn sh_pair_Keyed_u64<T>(x: (std::collections::BTreeMap<[u8; 2], u64>, u64), o: &mut Out<T>) { sh_Keyed(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Keyed_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::collections::BTreeMap<[u8; 2], u64>), String> { if s.some() { Ok(mk_pair_u64_Keyed(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Keyed_String<T>(x: Result<(u64, std::collections::BTreeMap<[u8; 2], u64>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Keyed(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Keyed<T>(s: &mut Src<'_, T>) -> (u64, std::collections::BTreeMap<[u8; 2], u64>) { (mk_u64(s), mk_Keyed(s)) }
fn sh_pair_u64_Keyed<T>(x: (u64, std::collections::BTreeMap<[u8; 2], u64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Keyed(x.1, o); }
fn mk_pair_res_Keyed_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::collections::BTreeMap<[u8; 2], u64>, String>, u64) { (mk_res_Keyed_String(s), mk_u64(s)) }
fn sh_pair_res_Keyed_String_u64<T>(x: (Result<std::collections::BTreeMap<[u8; 2], u64>, String>, u64), o: &mut Out<T>) { sh_res_Keyed_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Keyed_String<T>(s: &mut Src<'_, T>) -> Result<std::collections::BTreeMap<[u8; 2], u64>, String> { if s.some() { Ok(mk_Keyed(s)) } else { Err(mk_String(s)) } }
fn sh_res_Keyed_String<T>(x: Result<std::collections::BTreeMap<[u8; 2], u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Keyed(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Plain_u64<T>(s: &mut Src<'_, T>) -> (Option<Plain>, u64) { (mk_opt_Plain(s), mk_u64(s)) }
fn sh_pair_opt_Plain_u64<T>(x: (Option<Plain>, u64), o: &mut Out<T>) { sh_opt_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Plain<T>(s: &mut Src<'_, T>) -> Option<Plain> { if s.some() { Some(mk_Plain(s)) } else { None } }
fn sh_opt_Plain<T>(x: Option<Plain>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Plain(y, o) } None => o.say("none") } }
fn mk_Plain<T>(s: &mut Src<'_, T>) -> Plain { Plain { a: s.next() as u8, b: (s.next() % 2 == 0, s.next()) } }
fn sh_Plain<T>(x: Plain, o: &mut Out<T>) { o.say(x.a); o.say(x.b.0); o.say(x.b.1); }
fn mk_res_pair_Plain_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Plain, u64), String> { if s.some() { Ok(mk_pair_Plain_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Plain_u64_String<T>(x: Result<(Plain, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Plain_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Plain_u64<T>(s: &mut Src<'_, T>) -> (Plain, u64) { (mk_Plain(s), mk_u64(s)) }
fn sh_pair_Plain_u64<T>(x: (Plain, u64), o: &mut Out<T>) { sh_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Plain_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Plain), String> { if s.some() { Ok(mk_pair_u64_Plain(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Plain_String<T>(x: Result<(u64, Plain), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Plain(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Plain<T>(s: &mut Src<'_, T>) -> (u64, Plain) { (mk_u64(s), mk_Plain(s)) }
fn sh_pair_u64_Plain<T>(x: (u64, Plain), o: &mut Out<T>) { sh_u64(x.0, o); sh_Plain(x.1, o); }
fn mk_pair_res_Plain_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Plain, String>, u64) { (mk_res_Plain_String(s), mk_u64(s)) }
fn sh_pair_res_Plain_String_u64<T>(x: (Result<Plain, String>, u64), o: &mut Out<T>) { sh_res_Plain_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Plain_String<T>(s: &mut Src<'_, T>) -> Result<Plain, String> { if s.some() { Ok(mk_Plain(s)) } else { Err(mk_String(s)) } }
fn sh_res_Plain_String<T>(x: Result<Plain, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Plain(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Owned_u64<T>(s: &mut Src<'_, T>) -> (Option<Owned>, u64) { (mk_opt_Owned(s), mk_u64(s)) }
fn sh_pair_opt_Owned_u64<T>(x: (Option<Owned>, u64), o: &mut Out<T>) { sh_opt_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Owned<T>(s: &mut Src<'_, T>) -> Option<Owned> { if s.some() { Some(mk_Owned(s)) } else { None } }
fn sh_opt_Owned<T>(x: Option<Owned>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Owned(y, o) } None => o.say("none") } }
fn mk_Owned<T>(s: &mut Src<'_, T>) -> Owned { Owned { name: long(s.next()), n: s.next() } }
fn sh_Owned<T>(x: Owned, o: &mut Out<T>) { o.say(x.name); o.say(x.n); }
fn mk_res_pair_Owned_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Owned, u64), String> { if s.some() { Ok(mk_pair_Owned_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Owned_u64_String<T>(x: Result<(Owned, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Owned_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Owned_u64<T>(s: &mut Src<'_, T>) -> (Owned, u64) { (mk_Owned(s), mk_u64(s)) }
fn sh_pair_Owned_u64<T>(x: (Owned, u64), o: &mut Out<T>) { sh_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Owned_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Owned), String> { if s.some() { Ok(mk_pair_u64_Owned(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Owned_String<T>(x: Result<(u64, Owned), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Owned(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Owned<T>(s: &mut Src<'_, T>) -> (u64, Owned) { (mk_u64(s), mk_Owned(s)) }
fn sh_pair_u64_Owned<T>(x: (u64, Owned), o: &mut Out<T>) { sh_u64(x.0, o); sh_Owned(x.1, o); }
fn mk_pair_res_Owned_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Owned, String>, u64) { (mk_res_Owned_String(s), mk_u64(s)) }
fn sh_pair_res_Owned_String_u64<T>(x: (Result<Owned, String>, u64), o: &mut Out<T>) { sh_res_Owned_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Owned_String<T>(s: &mut Src<'_, T>) -> Result<Owned, String> { if s.some() { Ok(mk_Owned(s)) } else { Err(mk_String(s)) } }
fn sh_res_Owned_String<T>(x: Result<Owned, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Owned(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Enum_u64<T>(s: &mut Src<'_, T>) -> (Option<Enum>, u64) { (mk_opt_Enum(s), mk_u64(s)) }
fn sh_pair_opt_Enum_u64<T>(x: (Option<Enum>, u64), o: &mut Out<T>) { sh_opt_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Enum<T>(s: &mut Src<'_, T>) -> Option<Enum> { if s.some() { Some(mk_Enum(s)) } else { None } }
fn sh_opt_Enum<T>(x: Option<Enum>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Enum(y, o) } None => o.say("none") } }
fn mk_Enum<T>(s: &mut Src<'_, T>) -> Enum { { let n = s.next(); match n % 3 { 0 => Enum::Empty, 1 => Enum::Number(n), _ => Enum::Text { text: long(n) } } } }
fn sh_Enum<T>(x: Enum, o: &mut Out<T>) { match x { Enum::Empty => o.say("empty"), Enum::Number(n) => o.say(n), Enum::Text { text } => o.say(text) } }
fn mk_res_pair_Enum_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Enum, u64), String> { if s.some() { Ok(mk_pair_Enum_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Enum_u64_String<T>(x: Result<(Enum, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Enum_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Enum_u64<T>(s: &mut Src<'_, T>) -> (Enum, u64) { (mk_Enum(s), mk_u64(s)) }
fn sh_pair_Enum_u64<T>(x: (Enum, u64), o: &mut Out<T>) { sh_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Enum_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Enum), String> { if s.some() { Ok(mk_pair_u64_Enum(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Enum_String<T>(x: Result<(u64, Enum), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Enum(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Enum<T>(s: &mut Src<'_, T>) -> (u64, Enum) { (mk_u64(s), mk_Enum(s)) }
fn sh_pair_u64_Enum<T>(x: (u64, Enum), o: &mut Out<T>) { sh_u64(x.0, o); sh_Enum(x.1, o); }
fn mk_pair_res_Enum_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Enum, String>, u64) { (mk_res_Enum_String(s), mk_u64(s)) }
fn sh_pair_res_Enum_String_u64<T>(x: (Result<Enum, String>, u64), o: &mut Out<T>) { sh_res_Enum_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Enum_String<T>(s: &mut Src<'_, T>) -> Result<Enum, String> { if s.some() { Ok(mk_Enum(s)) } else { Err(mk_String(s)) } }
fn sh_res_Enum_String<T>(x: Result<Enum, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Enum(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Copied_u64<T>(s: &mut Src<'_, T>) -> (Option<Copied>, u64) { (mk_opt_Copied(s), mk_u64(s)) }
fn sh_pair_opt_Copied_u64<T>(x: (Option<Copied>, u64), o: &mut Out<T>) { sh_opt_Copied(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Copied<T>(s: &mut Src<'_, T>) -> Option<Copied> { if s.some() { Some(mk_Copied(s)) } else { None } }
fn sh_opt_Copied<T>(x: Option<Copied>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Copied(y, o) } None => o.say("none") } }
fn mk_res_pair_Copied_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Copied, u64), String> { if s.some() { Ok(mk_pair_Copied_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Copied_u64_String<T>(x: Result<(Copied, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Copied_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Copied_u64<T>(s: &mut Src<'_, T>) -> (Copied, u64) { (mk_Copied(s), mk_u64(s)) }
fn sh_pair_Copied_u64<T>(x: (Copied, u64), o: &mut Out<T>) { sh_Copied(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Copied_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Copied), String> { if s.some() { Ok(mk_pair_u64_Copied(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Copied_String<T>(x: Result<(u64, Copied), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Copied(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Copied<T>(s: &mut Src<'_, T>) -> (u64, Copied) { (mk_u64(s), mk_Copied(s)) }
fn sh_pair_u64_Copied<T>(x: (u64, Copied), o: &mut Out<T>) { sh_u64(x.0, o); sh_Copied(x.1, o); }
fn mk_pair_res_Copied_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Copied, String>, u64) { (mk_res_Copied_String(s), mk_u64(s)) }
fn sh_pair_res_Copied_String_u64<T>(x: (Result<Copied, String>, u64), o: &mut Out<T>) { sh_res_Copied_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Copied_String<T>(s: &mut Src<'_, T>) -> Result<Copied, String> { if s.some() { Ok(mk_Copied(s)) } else { Err(mk_String(s)) } }
fn sh_res_Copied_String<T>(x: Result<Copied, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Copied(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Tag_u64<T>(s: &mut Src<'_, T>) -> (Option<Tag<T>>, u64) { (mk_opt_Tag(s), mk_u64(s)) }
fn sh_pair_opt_Tag_u64<T>(x: (Option<Tag<T>>, u64), o: &mut Out<T>) { sh_opt_Tag(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Tag<T>(s: &mut Src<'_, T>) -> Option<Tag<T>> { if s.some() { Some(mk_Tag(s)) } else { None } }
fn sh_opt_Tag<T>(x: Option<Tag<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Tag(y, o) } None => o.say("none") } }
fn mk_res_pair_Tag_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Tag<T>, u64), String> { if s.some() { Ok(mk_pair_Tag_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Tag_u64_String<T>(x: Result<(Tag<T>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Tag_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Tag_u64<T>(s: &mut Src<'_, T>) -> (Tag<T>, u64) { (mk_Tag(s), mk_u64(s)) }
fn sh_pair_Tag_u64<T>(x: (Tag<T>, u64), o: &mut Out<T>) { sh_Tag(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Tag_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Tag<T>), String> { if s.some() { Ok(mk_pair_u64_Tag(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Tag_String<T>(x: Result<(u64, Tag<T>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Tag(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Tag<T>(s: &mut Src<'_, T>) -> (u64, Tag<T>) { (mk_u64(s), mk_Tag(s)) }
fn sh_pair_u64_Tag<T>(x: (u64, Tag<T>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Tag(x.1, o); }
fn mk_pair_res_Tag_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Tag<T>, String>, u64) { (mk_res_Tag_String(s), mk_u64(s)) }
fn sh_pair_res_Tag_String_u64<T>(x: (Result<Tag<T>, String>, u64), o: &mut Out<T>) { sh_res_Tag_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Tag_String<T>(s: &mut Src<'_, T>) -> Result<Tag<T>, String> { if s.some() { Ok(mk_Tag(s)) } else { Err(mk_String(s)) } }
fn sh_res_Tag_String<T>(x: Result<Tag<T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Tag(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Obj_u64<T>(s: &mut Src<'_, T>) -> (Option<Obj>, u64) { (mk_opt_Obj(s), mk_u64(s)) }
fn sh_pair_opt_Obj_u64<T>(x: (Option<Obj>, u64), o: &mut Out<T>) { sh_opt_Obj(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Obj<T>(s: &mut Src<'_, T>) -> Option<Obj> { if s.some() { Some(mk_Obj(s)) } else { None } }
fn sh_opt_Obj<T>(x: Option<Obj>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Obj(y, o) } None => o.say("none") } }
fn mk_res_pair_u64_Obj_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Obj), String> { if s.some() { Ok(mk_pair_u64_Obj(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Obj_String<T>(x: Result<(u64, Obj), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Obj(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Obj<T>(s: &mut Src<'_, T>) -> (u64, Obj) { (mk_u64(s), mk_Obj(s)) }
fn sh_pair_u64_Obj<T>(x: (u64, Obj), o: &mut Out<T>) { sh_u64(x.0, o); sh_Obj(x.1, o); }
fn mk_pair_res_Obj_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Obj, String>, u64) { (mk_res_Obj_String(s), mk_u64(s)) }
fn sh_pair_res_Obj_String_u64<T>(x: (Result<Obj, String>, u64), o: &mut Out<T>) { sh_res_Obj_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Obj_String<T>(s: &mut Src<'_, T>) -> Result<Obj, String> { if s.some() { Ok(mk_Obj(s)) } else { Err(mk_String(s)) } }
fn sh_res_Obj_String<T>(x: Result<Obj, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Obj(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_NonZero_u64<T>(s: &mut Src<'_, T>) -> (Option<std::num::NonZero<u32>>, u64) { (mk_opt_NonZero(s), mk_u64(s)) }
fn sh_pair_opt_NonZero_u64<T>(x: (Option<std::num::NonZero<u32>>, u64), o: &mut Out<T>) { sh_opt_NonZero(x.0, o); sh_u64(x.1, o); }
fn mk_opt_NonZero<T>(s: &mut Src<'_, T>) -> Option<std::num::NonZero<u32>> { if s.some() { Some(mk_NonZero(s)) } else { None } }
fn sh_opt_NonZero<T>(x: Option<std::num::NonZero<u32>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_NonZero(y, o) } None => o.say("none") } }
fn mk_NonZero<T>(s: &mut Src<'_, T>) -> std::num::NonZero<u32> { std::num::NonZero::new(s.next() as u32).unwrap() }
fn sh_NonZero<T>(x: std::num::NonZero<u32>, o: &mut Out<T>) { o.say(x); }
fn mk_res_pair_NonZero_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::num::NonZero<u32>, u64), String> { if s.some() { Ok(mk_pair_NonZero_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_NonZero_u64_String<T>(x: Result<(std::num::NonZero<u32>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_NonZero_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_NonZero_u64<T>(s: &mut Src<'_, T>) -> (std::num::NonZero<u32>, u64) { (mk_NonZero(s), mk_u64(s)) }
fn sh_pair_NonZero_u64<T>(x: (std::num::NonZero<u32>, u64), o: &mut Out<T>) { sh_NonZero(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_NonZero_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::num::NonZero<u32>), String> { if s.some() { Ok(mk_pair_u64_NonZero(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_NonZero_String<T>(x: Result<(u64, std::num::NonZero<u32>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_NonZero(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_NonZero<T>(s: &mut Src<'_, T>) -> (u64, std::num::NonZero<u32>) { (mk_u64(s), mk_NonZero(s)) }
fn sh_pair_u64_NonZero<T>(x: (u64, std::num::NonZero<u32>), o: &mut Out<T>) { sh_u64(x.0, o); sh_NonZero(x.1, o); }
fn mk_pair_res_NonZero_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::num::NonZero<u32>, String>, u64) { (mk_res_NonZero_String(s), mk_u64(s)) }
fn sh_pair_res_NonZero_String_u64<T>(x: (Result<std::num::NonZero<u32>, String>, u64), o: &mut Out<T>) { sh_res_NonZero_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_NonZero_String<T>(s: &mut Src<'_, T>) -> Result<std::num::NonZero<u32>, String> { if s.some() { Ok(mk_NonZero(s)) } else { Err(mk_String(s)) } }
fn sh_res_NonZero_String<T>(x: Result<std::num::NonZero<u32>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_NonZero(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Range_u64<T>(s: &mut Src<'_, T>) -> (Option<std::ops::Range<u64>>, u64) { (mk_opt_Range(s), mk_u64(s)) }
fn sh_pair_opt_Range_u64<T>(x: (Option<std::ops::Range<u64>>, u64), o: &mut Out<T>) { sh_opt_Range(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Range<T>(s: &mut Src<'_, T>) -> Option<std::ops::Range<u64>> { if s.some() { Some(mk_Range(s)) } else { None } }
fn sh_opt_Range<T>(x: Option<std::ops::Range<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Range(y, o) } None => o.say("none") } }
fn mk_Range<T>(s: &mut Src<'_, T>) -> std::ops::Range<u64> { { let a = s.next(); a..s.next() } }
fn sh_Range<T>(x: std::ops::Range<u64>, o: &mut Out<T>) { o.say(x.start); o.say(x.end); }
fn mk_res_pair_Range_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::ops::Range<u64>, u64), String> { if s.some() { Ok(mk_pair_Range_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Range_u64_String<T>(x: Result<(std::ops::Range<u64>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Range_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Range_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Range<u64>, u64) { (mk_Range(s), mk_u64(s)) }
fn sh_pair_Range_u64<T>(x: (std::ops::Range<u64>, u64), o: &mut Out<T>) { sh_Range(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Range_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::ops::Range<u64>), String> { if s.some() { Ok(mk_pair_u64_Range(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Range_String<T>(x: Result<(u64, std::ops::Range<u64>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Range(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Range<T>(s: &mut Src<'_, T>) -> (u64, std::ops::Range<u64>) { (mk_u64(s), mk_Range(s)) }
fn sh_pair_u64_Range<T>(x: (u64, std::ops::Range<u64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Range(x.1, o); }
fn mk_pair_res_Range_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::ops::Range<u64>, String>, u64) { (mk_res_Range_String(s), mk_u64(s)) }
fn sh_pair_res_Range_String_u64<T>(x: (Result<std::ops::Range<u64>, String>, u64), o: &mut Out<T>) { sh_res_Range_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Range_String<T>(s: &mut Src<'_, T>) -> Result<std::ops::Range<u64>, String> { if s.some() { Ok(mk_Range(s)) } else { Err(mk_String(s)) } }
fn sh_res_Range_String<T>(x: Result<std::ops::Range<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Range(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_U128_u64<T>(s: &mut Src<'_, T>) -> (Option<u128>, u64) { (mk_opt_U128(s), mk_u64(s)) }
fn sh_pair_opt_U128_u64<T>(x: (Option<u128>, u64), o: &mut Out<T>) { sh_opt_U128(x.0, o); sh_u64(x.1, o); }
fn mk_opt_U128<T>(s: &mut Src<'_, T>) -> Option<u128> { if s.some() { Some(mk_U128(s)) } else { None } }
fn sh_opt_U128<T>(x: Option<u128>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_U128(y, o) } None => o.say("none") } }
fn mk_U128<T>(s: &mut Src<'_, T>) -> u128 { { let a = s.next(); u128::from(a) << 64 | u128::from(s.next()) } }
fn sh_U128<T>(x: u128, o: &mut Out<T>) { o.say(x); }
fn mk_res_pair_U128_u64_String<T>(s: &mut Src<'_, T>) -> Result<(u128, u64), String> { if s.some() { Ok(mk_pair_U128_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_U128_u64_String<T>(x: Result<(u128, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_U128_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_U128_u64<T>(s: &mut Src<'_, T>) -> (u128, u64) { (mk_U128(s), mk_u64(s)) }
fn sh_pair_U128_u64<T>(x: (u128, u64), o: &mut Out<T>) { sh_U128(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_U128_String<T>(s: &mut Src<'_, T>) -> Result<(u64, u128), String> { if s.some() { Ok(mk_pair_u64_U128(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_U128_String<T>(x: Result<(u64, u128), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_U128(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_U128<T>(s: &mut Src<'_, T>) -> (u64, u128) { (mk_u64(s), mk_U128(s)) }
fn sh_pair_u64_U128<T>(x: (u64, u128), o: &mut Out<T>) { sh_u64(x.0, o); sh_U128(x.1, o); }
fn mk_pair_res_U128_String_u64<T>(s: &mut Src<'_, T>) -> (Result<u128, String>, u64) { (mk_res_U128_String(s), mk_u64(s)) }
fn sh_pair_res_U128_String_u64<T>(x: (Result<u128, String>, u64), o: &mut Out<T>) { sh_res_U128_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_U128_String<T>(s: &mut Src<'_, T>) -> Result<u128, String> { if s.some() { Ok(mk_U128(s)) } else { Err(mk_String(s)) } }
fn sh_res_U128_String<T>(x: Result<u128, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_U128(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Ip_u64<T>(s: &mut Src<'_, T>) -> (Option<std::net::IpAddr>, u64) { (mk_opt_Ip(s), mk_u64(s)) }
fn sh_pair_opt_Ip_u64<T>(x: (Option<std::net::IpAddr>, u64), o: &mut Out<T>) { sh_opt_Ip(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Ip<T>(s: &mut Src<'_, T>) -> Option<std::net::IpAddr> { if s.some() { Some(mk_Ip(s)) } else { None } }
fn sh_opt_Ip<T>(x: Option<std::net::IpAddr>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Ip(y, o) } None => o.say("none") } }
fn mk_Ip<T>(s: &mut Src<'_, T>) -> std::net::IpAddr { { let n = s.next(); if n % 2 == 0 { std::net::Ipv4Addr::from(n as u32).into() } else { std::net::Ipv6Addr::from(u128::from(n) << 64 | 1).into() } } }
fn sh_Ip<T>(x: std::net::IpAddr, o: &mut Out<T>) { o.say(x); }
fn mk_res_pair_Ip_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::net::IpAddr, u64), String> { if s.some() { Ok(mk_pair_Ip_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Ip_u64_String<T>(x: Result<(std::net::IpAddr, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Ip_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Ip_u64<T>(s: &mut Src<'_, T>) -> (std::net::IpAddr, u64) { (mk_Ip(s), mk_u64(s)) }
fn sh_pair_Ip_u64<T>(x: (std::net::IpAddr, u64), o: &mut Out<T>) { sh_Ip(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Ip_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::net::IpAddr), String> { if s.some() { Ok(mk_pair_u64_Ip(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Ip_String<T>(x: Result<(u64, std::net::IpAddr), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Ip(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Ip<T>(s: &mut Src<'_, T>) -> (u64, std::net::IpAddr) { (mk_u64(s), mk_Ip(s)) }
fn sh_pair_u64_Ip<T>(x: (u64, std::net::IpAddr), o: &mut Out<T>) { sh_u64(x.0, o); sh_Ip(x.1, o); }
fn mk_pair_res_Ip_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::net::IpAddr, String>, u64) { (mk_res_Ip_String(s), mk_u64(s)) }
fn sh_pair_res_Ip_String_u64<T>(x: (Result<std::net::IpAddr, String>, u64), o: &mut Out<T>) { sh_res_Ip_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Ip_String<T>(s: &mut Src<'_, T>) -> Result<std::net::IpAddr, String> { if s.some() { Ok(mk_Ip(s)) } else { Err(mk_String(s)) } }
fn sh_res_Ip_String<T>(x: Result<std::net::IpAddr, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Ip(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Whole_u64<T>(s: &mut Src<'_, T>) -> (Option<std::ops::RangeInclusive<u64>>, u64) { (mk_opt_Whole(s), mk_u64(s)) }
fn sh_pair_opt_Whole_u64<T>(x: (Option<std::ops::RangeInclusive<u64>>, u64), o: &mut Out<T>) { sh_opt_Whole(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Whole<T>(s: &mut Src<'_, T>) -> Option<std::ops::RangeInclusive<u64>> { if s.some() { Some(mk_Whole(s)) } else { None } }
fn sh_opt_Whole<T>(x: Option<std::ops::RangeInclusive<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Whole(y, o) } None => o.say("none") } }
fn mk_Whole<T>(s: &mut Src<'_, T>) -> std::ops::RangeInclusive<u64> { { let a = s.next(); a..=s.next() } }
fn sh_Whole<T>(x: std::ops::RangeInclusive<u64>, o: &mut Out<T>) { o.say(x.start()); o.say(x.end()); }
fn mk_res_pair_Whole_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::ops::RangeInclusive<u64>, u64), String> { if s.some() { Ok(mk_pair_Whole_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Whole_u64_String<T>(x: Result<(std::ops::RangeInclusive<u64>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Whole_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Whole_u64<T>(s: &mut Src<'_, T>) -> (std::ops::RangeInclusive<u64>, u64) { (mk_Whole(s), mk_u64(s)) }
fn sh_pair_Whole_u64<T>(x: (std::ops::RangeInclusive<u64>, u64), o: &mut Out<T>) { sh_Whole(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Whole_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::ops::RangeInclusive<u64>), String> { if s.some() { Ok(mk_pair_u64_Whole(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Whole_String<T>(x: Result<(u64, std::ops::RangeInclusive<u64>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Whole(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Whole<T>(s: &mut Src<'_, T>) -> (u64, std::ops::RangeInclusive<u64>) { (mk_u64(s), mk_Whole(s)) }
fn sh_pair_u64_Whole<T>(x: (u64, std::ops::RangeInclusive<u64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Whole(x.1, o); }
fn mk_pair_res_Whole_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::ops::RangeInclusive<u64>, String>, u64) { (mk_res_Whole_String(s), mk_u64(s)) }
fn sh_pair_res_Whole_String_u64<T>(x: (Result<std::ops::RangeInclusive<u64>, String>, u64), o: &mut Out<T>) { sh_res_Whole_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Whole_String<T>(s: &mut Src<'_, T>) -> Result<std::ops::RangeInclusive<u64>, String> { if s.some() { Ok(mk_Whole(s)) } else { Err(mk_String(s)) } }
fn sh_res_Whole_String<T>(x: Result<std::ops::RangeInclusive<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Whole(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_OsPath_u64<T>(s: &mut Src<'_, T>) -> (Option<std::path::PathBuf>, u64) { (mk_opt_OsPath(s), mk_u64(s)) }
fn sh_pair_opt_OsPath_u64<T>(x: (Option<std::path::PathBuf>, u64), o: &mut Out<T>) { sh_opt_OsPath(x.0, o); sh_u64(x.1, o); }
fn mk_opt_OsPath<T>(s: &mut Src<'_, T>) -> Option<std::path::PathBuf> { if s.some() { Some(mk_OsPath(s)) } else { None } }
fn sh_opt_OsPath<T>(x: Option<std::path::PathBuf>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_OsPath(y, o) } None => o.say("none") } }
fn mk_OsPath<T>(s: &mut Src<'_, T>) -> std::path::PathBuf { long(s.next()).into() }
fn sh_OsPath<T>(x: std::path::PathBuf, o: &mut Out<T>) { o.say(x.display()); }
fn mk_res_pair_OsPath_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::path::PathBuf, u64), String> { if s.some() { Ok(mk_pair_OsPath_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_OsPath_u64_String<T>(x: Result<(std::path::PathBuf, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_OsPath_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_OsPath_u64<T>(s: &mut Src<'_, T>) -> (std::path::PathBuf, u64) { (mk_OsPath(s), mk_u64(s)) }
fn sh_pair_OsPath_u64<T>(x: (std::path::PathBuf, u64), o: &mut Out<T>) { sh_OsPath(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_OsPath_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::path::PathBuf), String> { if s.some() { Ok(mk_pair_u64_OsPath(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_OsPath_String<T>(x: Result<(u64, std::path::PathBuf), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_OsPath(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_OsPath<T>(s: &mut Src<'_, T>) -> (u64, std::path::PathBuf) { (mk_u64(s), mk_OsPath(s)) }
fn sh_pair_u64_OsPath<T>(x: (u64, std::path::PathBuf), o: &mut Out<T>) { sh_u64(x.0, o); sh_OsPath(x.1, o); }
fn mk_pair_res_OsPath_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::path::PathBuf, String>, u64) { (mk_res_OsPath_String(s), mk_u64(s)) }
fn sh_pair_res_OsPath_String_u64<T>(x: (Result<std::path::PathBuf, String>, u64), o: &mut Out<T>) { sh_res_OsPath_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_OsPath_String<T>(s: &mut Src<'_, T>) -> Result<std::path::PathBuf, String> { if s.some() { Ok(mk_OsPath(s)) } else { Err(mk_String(s)) } }
fn sh_res_OsPath_String<T>(x: Result<std::path::PathBuf, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_OsPath(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_pair_PathCow_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::borrow::Cow<'static, std::path::Path>, u64), String> { if s.some() { Ok(mk_pair_PathCow_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_PathCow_u64_String<T>(x: Result<(std::borrow::Cow<'static, std::path::Path>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_PathCow_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_PathCow_u64<T>(s: &mut Src<'_, T>) -> (std::borrow::Cow<'static, std::path::Path>, u64) { (mk_PathCow(s), mk_u64(s)) }
fn sh_pair_PathCow_u64<T>(x: (std::borrow::Cow<'static, std::path::Path>, u64), o: &mut Out<T>) { sh_PathCow(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_PathCow_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::borrow::Cow<'static, std::path::Path>), String> { if s.some() { Ok(mk_pair_u64_PathCow(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_PathCow_String<T>(x: Result<(u64, std::borrow::Cow<'static, std::path::Path>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_PathCow(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_PathCow<T>(s: &mut Src<'_, T>) -> (u64, std::borrow::Cow<'static, std::path::Path>) { (mk_u64(s), mk_PathCow(s)) }
fn sh_pair_u64_PathCow<T>(x: (u64, std::borrow::Cow<'static, std::path::Path>), o: &mut Out<T>) { sh_u64(x.0, o); sh_PathCow(x.1, o); }
fn mk_pair_opt_T_u64<T>(s: &mut Src<'_, T>) -> (Option<T>, u64) { (mk_opt_T(s), mk_u64(s)) }
fn sh_pair_opt_T_u64<T>(x: (Option<T>, u64), o: &mut Out<T>) { sh_opt_T(x.0, o); sh_u64(x.1, o); }
fn mk_opt_T<T>(s: &mut Src<'_, T>) -> Option<T> { if s.some() { Some(mk_T(s)) } else { None } }
fn sh_opt_T<T>(x: Option<T>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_T(y, o) } None => o.say("none") } }
fn mk_res_pair_T_u64_String<T>(s: &mut Src<'_, T>) -> Result<(T, u64), String> { if s.some() { Ok(mk_pair_T_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_T_u64_String<T>(x: Result<(T, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_T_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_T_u64<T>(s: &mut Src<'_, T>) -> (T, u64) { (mk_T(s), mk_u64(s)) }
fn sh_pair_T_u64<T>(x: (T, u64), o: &mut Out<T>) { sh_T(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_T_String<T>(s: &mut Src<'_, T>) -> Result<(u64, T), String> { if s.some() { Ok(mk_pair_u64_T(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_T_String<T>(x: Result<(u64, T), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_T(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_T<T>(s: &mut Src<'_, T>) -> (u64, T) { (mk_u64(s), mk_T(s)) }
fn sh_pair_u64_T<T>(x: (u64, T), o: &mut Out<T>) { sh_u64(x.0, o); sh_T(x.1, o); }
fn mk_pair_res_T_String_u64<T>(s: &mut Src<'_, T>) -> (Result<T, String>, u64) { (mk_res_T_String(s), mk_u64(s)) }
fn sh_pair_res_T_String_u64<T>(x: (Result<T, String>, u64), o: &mut Out<T>) { sh_res_T_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_T_String<T>(s: &mut Src<'_, T>) -> Result<T, String> { if s.some() { Ok(mk_T(s)) } else { Err(mk_String(s)) } }
fn sh_res_T_String<T>(x: Result<T, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_T(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_VecT_u64<T>(s: &mut Src<'_, T>) -> (Option<Vec<T>>, u64) { (mk_opt_VecT(s), mk_u64(s)) }
fn sh_pair_opt_VecT_u64<T>(x: (Option<Vec<T>>, u64), o: &mut Out<T>) { sh_opt_VecT(x.0, o); sh_u64(x.1, o); }
fn mk_opt_VecT<T>(s: &mut Src<'_, T>) -> Option<Vec<T>> { if s.some() { Some(mk_VecT(s)) } else { None } }
fn sh_opt_VecT<T>(x: Option<Vec<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_VecT(y, o) } None => o.say("none") } }
fn mk_VecT<T>(s: &mut Src<'_, T>) -> Vec<T> { (0..s.count()).map(|_| s.value()).collect() }
fn sh_VecT<T>(x: Vec<T>, o: &mut Out<T>) { o.say(x.len()); for y in x { o.say("T"); o.values.push(y); } }
fn mk_res_pair_VecT_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Vec<T>, u64), String> { if s.some() { Ok(mk_pair_VecT_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_VecT_u64_String<T>(x: Result<(Vec<T>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_VecT_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_VecT_u64<T>(s: &mut Src<'_, T>) -> (Vec<T>, u64) { (mk_VecT(s), mk_u64(s)) }
fn sh_pair_VecT_u64<T>(x: (Vec<T>, u64), o: &mut Out<T>) { sh_VecT(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_VecT_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Vec<T>), String> { if s.some() { Ok(mk_pair_u64_VecT(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_VecT_String<T>(x: Result<(u64, Vec<T>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_VecT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_VecT<T>(s: &mut Src<'_, T>) -> (u64, Vec<T>) { (mk_u64(s), mk_VecT(s)) }
fn sh_pair_u64_VecT<T>(x: (u64, Vec<T>), o: &mut Out<T>) { sh_u64(x.0, o); sh_VecT(x.1, o); }
fn mk_pair_res_VecT_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Vec<T>, String>, u64) { (mk_res_VecT_String(s), mk_u64(s)) }
fn sh_pair_res_VecT_String_u64<T>(x: (Result<Vec<T>, String>, u64), o: &mut Out<T>) { sh_res_VecT_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_VecT_String<T>(s: &mut Src<'_, T>) -> Result<Vec<T>, String> { if s.some() { Ok(mk_VecT(s)) } else { Err(mk_String(s)) } }
fn sh_res_VecT_String<T>(x: Result<Vec<T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_VecT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_MapT_u64<T>(s: &mut Src<'_, T>) -> (Option<std::collections::BTreeMap<u64, T>>, u64) { (mk_opt_MapT(s), mk_u64(s)) }
fn sh_pair_opt_MapT_u64<T>(x: (Option<std::collections::BTreeMap<u64, T>>, u64), o: &mut Out<T>) { sh_opt_MapT(x.0, o); sh_u64(x.1, o); }
fn mk_opt_MapT<T>(s: &mut Src<'_, T>) -> Option<std::collections::BTreeMap<u64, T>> { if s.some() { Some(mk_MapT(s)) } else { None } }
fn sh_opt_MapT<T>(x: Option<std::collections::BTreeMap<u64, T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_MapT(y, o) } None => o.say("none") } }
fn mk_MapT<T>(s: &mut Src<'_, T>) -> std::collections::BTreeMap<u64, T> { (0..s.count()).map(|_| (s.next(), s.value())).collect() }
fn sh_MapT<T>(x: std::collections::BTreeMap<u64, T>, o: &mut Out<T>) { o.say(x.len()); for (k, y) in x { o.say(k); o.say("T"); o.values.push(y); } }
fn mk_res_pair_MapT_u64_String<T>(s: &mut Src<'_, T>) -> Result<(std::collections::BTreeMap<u64, T>, u64), String> { if s.some() { Ok(mk_pair_MapT_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_MapT_u64_String<T>(x: Result<(std::collections::BTreeMap<u64, T>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_MapT_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_MapT_u64<T>(s: &mut Src<'_, T>) -> (std::collections::BTreeMap<u64, T>, u64) { (mk_MapT(s), mk_u64(s)) }
fn sh_pair_MapT_u64<T>(x: (std::collections::BTreeMap<u64, T>, u64), o: &mut Out<T>) { sh_MapT(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_MapT_String<T>(s: &mut Src<'_, T>) -> Result<(u64, std::collections::BTreeMap<u64, T>), String> { if s.some() { Ok(mk_pair_u64_MapT(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_MapT_String<T>(x: Result<(u64, std::collections::BTreeMap<u64, T>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_MapT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_MapT<T>(s: &mut Src<'_, T>) -> (u64, std::collections::BTreeMap<u64, T>) { (mk_u64(s), mk_MapT(s)) }
fn sh_pair_u64_MapT<T>(x: (u64, std::collections::BTreeMap<u64, T>), o: &mut Out<T>) { sh_u64(x.0, o); sh_MapT(x.1, o); }
fn mk_pair_res_MapT_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::collections::BTreeMap<u64, T>, String>, u64) { (mk_res_MapT_String(s), mk_u64(s)) }
fn sh_pair_res_MapT_String_u64<T>(x: (Result<std::collections::BTreeMap<u64, T>, String>, u64), o: &mut Out<T>) { sh_res_MapT_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_MapT_String<T>(s: &mut Src<'_, T>) -> Result<std::collections::BTreeMap<u64, T>, String> { if s.some() { Ok(mk_MapT(s)) } else { Err(mk_String(s)) } }
fn sh_res_MapT_String<T>(x: Result<std::collections::BTreeMap<u64, T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_MapT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Shelf_u64<T>(s: &mut Src<'_, T>) -> (Option<Shelf<T>>, u64) { (mk_opt_Shelf(s), mk_u64(s)) }
fn sh_pair_opt_Shelf_u64<T>(x: (Option<Shelf<T>>, u64), o: &mut Out<T>) { sh_opt_Shelf(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Shelf<T>(s: &mut Src<'_, T>) -> Option<Shelf<T>> { if s.some() { Some(mk_Shelf(s)) } else { None } }
fn sh_opt_Shelf<T>(x: Option<Shelf<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Shelf(y, o) } None => o.say("none") } }
fn mk_res_pair_Shelf_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Shelf<T>, u64), String> { if s.some() { Ok(mk_pair_Shelf_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Shelf_u64_String<T>(x: Result<(Shelf<T>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Shelf_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Shelf_u64<T>(s: &mut Src<'_, T>) -> (Shelf<T>, u64) { (mk_Shelf(s), mk_u64(s)) }
fn sh_pair_Shelf_u64<T>(x: (Shelf<T>, u64), o: &mut Out<T>) { sh_Shelf(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Shelf_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Shelf<T>), String> { if s.some() { Ok(mk_pair_u64_Shelf(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Shelf_String<T>(x: Result<(u64, Shelf<T>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Shelf(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Shelf<T>(s: &mut Src<'_, T>) -> (u64, Shelf<T>) { (mk_u64(s), mk_Shelf(s)) }
fn sh_pair_u64_Shelf<T>(x: (u64, Shelf<T>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Shelf(x.1, o); }
fn mk_pair_res_Shelf_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Shelf<T>, String>, u64) { (mk_res_Shelf_String(s), mk_u64(s)) }
fn sh_pair_res_Shelf_String_u64<T>(x: (Result<Shelf<T>, String>, u64), o: &mut Out<T>) { sh_res_Shelf_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Shelf_String<T>(s: &mut Src<'_, T>) -> Result<Shelf<T>, String> { if s.some() { Ok(mk_Shelf(s)) } else { Err(mk_String(s)) } }
fn sh_res_Shelf_String<T>(x: Result<Shelf<T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Shelf(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Roll_u64<T>(s: &mut Src<'_, T>) -> (Option<Box<Row<T>>>, u64) { (mk_opt_Roll(s), mk_u64(s)) }
fn sh_pair_opt_Roll_u64<T>(x: (Option<Box<Row<T>>>, u64), o: &mut Out<T>) { sh_opt_Roll(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Roll<T>(s: &mut Src<'_, T>) -> Option<Box<Row<T>>> { if s.some() { Some(mk_Roll(s)) } else { None } }
fn sh_opt_Roll<T>(x: Option<Box<Row<T>>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Roll(y, o) } None => o.say("none") } }
fn mk_Roll<T>(s: &mut Src<'_, T>) -> Box<Row<T>> { rolled((0..s.count()).map(|_| s.value()).collect()) }
fn sh_Roll<T>(x: Box<Row<T>>, o: &mut Out<T>) { o.say(x.0.len()); for y in unsafe { Box::from_raw(Box::into_raw(x) as *mut [T]) }.into_vec() { o.say("T"); o.values.push(y); } }
fn mk_res_pair_Roll_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Box<Row<T>>, u64), String> { if s.some() { Ok(mk_pair_Roll_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Roll_u64_String<T>(x: Result<(Box<Row<T>>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Roll_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Roll_u64<T>(s: &mut Src<'_, T>) -> (Box<Row<T>>, u64) { (mk_Roll(s), mk_u64(s)) }
fn sh_pair_Roll_u64<T>(x: (Box<Row<T>>, u64), o: &mut Out<T>) { sh_Roll(x.0, o); sh_u64(x.1, o); }
fn mk_res_pair_u64_Roll_String<T>(s: &mut Src<'_, T>) -> Result<(u64, Box<Row<T>>), String> { if s.some() { Ok(mk_pair_u64_Roll(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_u64_Roll_String<T>(x: Result<(u64, Box<Row<T>>), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_u64_Roll(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_u64_Roll<T>(s: &mut Src<'_, T>) -> (u64, Box<Row<T>>) { (mk_u64(s), mk_Roll(s)) }
fn sh_pair_u64_Roll<T>(x: (u64, Box<Row<T>>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Roll(x.1, o); }
fn mk_pair_arr_Roll_u64<T>(s: &mut Src<'_, T>) -> ([Box<Row<T>>; 2], u64) { (mk_arr_Roll(s), mk_u64(s)) }
fn sh_pair_arr_Roll_u64<T>(x: ([Box<Row<T>>; 2], u64), o: &mut Out<T>) { sh_arr_Roll(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Roll<T>(s: &mut Src<'_, T>) -> [Box<Row<T>>; 2] { [mk_Roll(s), mk_Roll(s)] }
fn sh_arr_Roll<T>(x: [Box<Row<T>>; 2], o: &mut Out<T>) { for y in x { sh_Roll(y, o) } }
fn mk_pair_res_Roll_String_u64<T>(s: &mut Src<'_, T>) -> (Result<Box<Row<T>>, String>, u64) { (mk_res_Roll_String(s), mk_u64(s)) }
fn sh_pair_res_Roll_String_u64<T>(x: (Result<Box<Row<T>>, String>, u64), o: &mut Out<T>) { sh_res_Roll_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Roll_String<T>(s: &mut Src<'_, T>) -> Result<Box<Row<T>>, String> { if s.some() { Ok(mk_Roll(s)) } else { Err(mk_String(s)) } }
fn sh_res_Roll_String<T>(x: Result<Box<Row<T>>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Roll(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_res_Steps_String_u64<T>(s: &mut Src<'_, T>) -> (Result<impl Iterator<Item = u64> + use<T>, String>, u64) { (mk_res_Steps_String(s), mk_u64(s)) }
fn sh_pair_res_Steps_String_u64<T>(x: (Result<impl Iterator<Item = u64>, String>, u64), o: &mut Out<T>) { sh_res_Steps_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Steps_String<T>(s: &mut Src<'_, T>) -> Result<impl Iterator<Item = u64> + use<T>, String> { if s.some() { Ok(mk_Steps(s)) } else { Err(mk_String(s)) } }
fn sh_res_Steps_String<T>(x: Result<impl Iterator<Item = u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Steps(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Call_u64<T>(s: &mut Src<'_, T>) -> (Option<impl Fn(u64) -> u64 + use<T>>, u64) { (mk_opt_Call(s), mk_u64(s)) }
fn sh_pair_opt_Call_u64<T>(x: (Option<impl Fn(u64) -> u64>, u64), o: &mut Out<T>) { sh_opt_Call(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Call<T>(s: &mut Src<'_, T>) -> Option<impl Fn(u64) -> u64 + use<T>> { if s.some() { Some(mk_Call(s)) } else { None } }
fn sh_opt_Call<T>(x: Option<impl Fn(u64) -> u64>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Call(y, o) } None => o.say("none") } }
fn mk_Call<T>(s: &mut Src<'_, T>) -> impl Fn(u64) -> u64 + use<T> { adding(s.next()) }
fn sh_Call<T>(x: impl Fn(u64) -> u64, o: &mut Out<T>) { o.say(x(1)); }
fn mk_res_pair_Call_u64_String<T>(s: &mut Src<'_, T>) -> Result<(impl Fn(u64) -> u64 + use<T>, u64), String> { if s.some() { Ok(mk_pair_Call_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_Call_u64_String<T>(x: Result<(impl Fn(u64) -> u64, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_Call_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Call_u64<T>(s: &mut Src<'_, T>) -> (impl Fn(u64) -> u64 + use<T>, u64) { (mk_Call(s), mk_u64(s)) }
fn sh_pair_Call_u64<T>(x: (impl Fn(u64) -> u64, u64), o: &mut Out<T>) { sh_Call(x.0, o); sh_u64(x.1, o); }
fn mk_pair_res_Call_String_u64<T>(s: &mut Src<'_, T>) -> (Result<impl Fn(u64) -> u64 + use<T>, String>, u64) { (mk_res_Call_String(s), mk_u64(s)) }
fn sh_pair_res_Call_String_u64<T>(x: (Result<impl Fn(u64) -> u64, String>, u64), o: &mut Out<T>) { sh_res_Call_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Call_String<T>(s: &mut Src<'_, T>) -> Result<impl Fn(u64) -> u64 + use<T>, String> { if s.some() { Ok(mk_Call(s)) } else { Err(mk_String(s)) } }
fn sh_res_Call_String<T>(x: Result<impl Fn(u64) -> u64, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Call(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_arr_pair_str_u64<'a, T>(s: &mut Src<'a, T>) -> [(&'a str, u64); 2] { [mk_pair_str_u64(s), mk_pair_str_u64(s)] }
fn sh_arr_pair_str_u64<T>(x: [(&str, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_str_u64(y, o) } }
fn mk_pair_arr_str_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a str; 2], u64) { (mk_arr_str(s), mk_u64(s)) }
fn sh_pair_arr_str_u64<T>(x: ([&str; 2], u64), o: &mut Out<T>) { sh_arr_str(x.0, o); sh_u64(x.1, o); }
fn mk_arr_str<'a, T>(s: &mut Src<'a, T>) -> [&'a str; 2] { [mk_str(s), mk_str(s)] }
fn sh_arr_str<T>(x: [&str; 2], o: &mut Out<T>) { for y in x { sh_str(y, o) } }
fn mk_pair_arr_SliceU64_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a [u64]; 2], u64) { (mk_arr_SliceU64(s), mk_u64(s)) }
fn sh_pair_arr_SliceU64_u64<T>(x: ([&[u64]; 2], u64), o: &mut Out<T>) { sh_arr_SliceU64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_SliceU64<'a, T>(s: &mut Src<'a, T>) -> [&'a [u64]; 2] { [mk_SliceU64(s), mk_SliceU64(s)] }
fn sh_arr_SliceU64<T>(x: [&[u64]; 2], o: &mut Out<T>) { for y in x { sh_SliceU64(y, o) } }
fn mk_pair_arr_Spans_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a [std::ops::Range<u64>]; 2], u64) { (mk_arr_Spans(s), mk_u64(s)) }
fn sh_pair_arr_Spans_u64<T>(x: ([&[std::ops::Range<u64>]; 2], u64), o: &mut Out<T>) { sh_arr_Spans(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Spans<'a, T>(s: &mut Src<'a, T>) -> [&'a [std::ops::Range<u64>]; 2] { [mk_Spans(s), mk_Spans(s)] }
fn sh_arr_Spans<T>(x: [&[std::ops::Range<u64>]; 2], o: &mut Out<T>) { for y in x { sh_Spans(y, o) } }
fn mk_pair_vec_Spans_u64<'a, T>(s: &mut Src<'a, T>) -> (Vec<&'a [std::ops::Range<u64>]>, u64) { (mk_vec_Spans(s), mk_u64(s)) }
fn sh_pair_vec_Spans_u64<T>(x: (Vec<&[std::ops::Range<u64>]>, u64), o: &mut Out<T>) { sh_vec_Spans(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Spans<'a, T>(s: &mut Src<'a, T>) -> Vec<&'a [std::ops::Range<u64>]> { (0..s.count()).map(|_| mk_Spans(s)).collect() }
fn sh_vec_Spans<T>(x: Vec<&[std::ops::Range<u64>]>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Spans(y, o) } }
fn mk_pair_res_Spans_String_u64<'a, T>(s: &mut Src<'a, T>) -> (Result<&'a [std::ops::Range<u64>], String>, u64) { (mk_res_Spans_String(s), mk_u64(s)) }
fn sh_pair_res_Spans_String_u64<T>(x: (Result<&[std::ops::Range<u64>], String>, u64), o: &mut Out<T>) { sh_res_Spans_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_Spans_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a [std::ops::Range<u64>], String> { if s.some() { Ok(mk_Spans(s)) } else { Err(mk_String(s)) } }
fn sh_res_Spans_String<T>(x: Result<&[std::ops::Range<u64>], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Spans(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_arr_RefT_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a T; 2], u64) { (mk_arr_RefT(s), mk_u64(s)) }
fn sh_pair_arr_RefT_u64<T: Clone>(x: ([&T; 2], u64), o: &mut Out<T>) { sh_arr_RefT(x.0, o); sh_u64(x.1, o); }
fn mk_arr_RefT<'a, T>(s: &mut Src<'a, T>) -> [&'a T; 2] { [mk_RefT(s), mk_RefT(s)] }
fn sh_arr_RefT<T: Clone>(x: [&T; 2], o: &mut Out<T>) { for y in x { sh_RefT(y, o) } }
fn mk_pair_vec_RefT_u64<'a, T>(s: &mut Src<'a, T>) -> (Vec<&'a T>, u64) { (mk_vec_RefT(s), mk_u64(s)) }
fn sh_pair_vec_RefT_u64<T: Clone>(x: (Vec<&T>, u64), o: &mut Out<T>) { sh_vec_RefT(x.0, o); sh_u64(x.1, o); }
fn mk_vec_RefT<'a, T>(s: &mut Src<'a, T>) -> Vec<&'a T> { (0..s.count()).map(|_| mk_RefT(s)).collect() }
fn sh_vec_RefT<T: Clone>(x: Vec<&T>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_RefT(y, o) } }
fn mk_pair_arr_SliceT_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a [T]; 2], u64) { (mk_arr_SliceT(s), mk_u64(s)) }
fn sh_pair_arr_SliceT_u64<T: Clone>(x: ([&[T]; 2], u64), o: &mut Out<T>) { sh_arr_SliceT(x.0, o); sh_u64(x.1, o); }
fn mk_arr_SliceT<'a, T>(s: &mut Src<'a, T>) -> [&'a [T]; 2] { [mk_SliceT(s), mk_SliceT(s)] }
fn sh_arr_SliceT<T: Clone>(x: [&[T]; 2], o: &mut Out<T>) { for y in x { sh_SliceT(y, o) } }
fn mk_pair_vec_SliceT_u64<'a, T>(s: &mut Src<'a, T>) -> (Vec<&'a [T]>, u64) { (mk_vec_SliceT(s), mk_u64(s)) }
fn sh_pair_vec_SliceT_u64<T: Clone>(x: (Vec<&[T]>, u64), o: &mut Out<T>) { sh_vec_SliceT(x.0, o); sh_u64(x.1, o); }
fn mk_vec_SliceT<'a, T>(s: &mut Src<'a, T>) -> Vec<&'a [T]> { (0..s.count()).map(|_| mk_SliceT(s)).collect() }
fn sh_vec_SliceT<T: Clone>(x: Vec<&[T]>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_SliceT(y, o) } }
fn mk_pair_arr_Strip_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a Row<T>; 2], u64) { (mk_arr_Strip(s), mk_u64(s)) }
fn sh_pair_arr_Strip_u64<T: Clone>(x: ([&Row<T>; 2], u64), o: &mut Out<T>) { sh_arr_Strip(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Strip<'a, T>(s: &mut Src<'a, T>) -> [&'a Row<T>; 2] { [mk_Strip(s), mk_Strip(s)] }
fn sh_arr_Strip<T: Clone>(x: [&Row<T>; 2], o: &mut Out<T>) { for y in x { sh_Strip(y, o) } }
fn mk_pair_arr_RefObj_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a Obj; 2], u64) { (mk_arr_RefObj(s), mk_u64(s)) }
fn sh_pair_arr_RefObj_u64<T>(x: ([&Obj; 2], u64), o: &mut Out<T>) { sh_arr_RefObj(x.0, o); sh_u64(x.1, o); }
fn mk_arr_RefObj<'a, T>(s: &mut Src<'a, T>) -> [&'a Obj; 2] { [mk_RefObj(s), mk_RefObj(s)] }
fn sh_arr_RefObj<T>(x: [&Obj; 2], o: &mut Out<T>) { for y in x { sh_RefObj(y, o) } }
fn mk_pair_opt_MutObj_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a mut Obj>, u64) { (mk_opt_MutObj(s), mk_u64(s)) }
fn mk_opt_MutObj<'a, T>(s: &mut Src<'a, T>) -> Option<&'a mut Obj> { if s.some() { Some(mk_MutObj(s)) } else { None } }
fn mk_opt_pair_u64_MutObj<'a, T>(s: &mut Src<'a, T>) -> Option<(u64, &'a mut Obj)> { if s.some() { Some(mk_pair_u64_MutObj(s)) } else { None } }
fn mk_pair_u64_MutObj<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a mut Obj) { (mk_u64(s), mk_MutObj(s)) }
fn mk_pair_opt_MutsT_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a mut [T]>, u64) { (mk_opt_MutsT(s), mk_u64(s)) }
fn mk_opt_MutsT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a mut [T]> { if s.some() { Some(mk_MutsT(s)) } else { None } }
fn mk_MutsT<'a, T>(s: &mut Src<'a, T>) -> &'a mut [T] { { let count = s.count(); s.changed_all(count) } }
fn mk_opt_pair_MutsT_u64<'a, T>(s: &mut Src<'a, T>) -> Option<(&'a mut [T], u64)> { if s.some() { Some(mk_pair_MutsT_u64(s)) } else { None } }
fn mk_pair_MutsT_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a mut [T], u64) { (mk_MutsT(s), mk_u64(s)) }
fn mk_opt_pair_u64_MutsT<'a, T>(s: &mut Src<'a, T>) -> Option<(u64, &'a mut [T])> { if s.some() { Some(mk_pair_u64_MutsT(s)) } else { None } }
fn mk_pair_u64_MutsT<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a mut [T]) { (mk_u64(s), mk_MutsT(s)) }
fn mk_pair_opt_MutsU64_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a mut [u64]>, u64) { (mk_opt_MutsU64(s), mk_u64(s)) }
fn mk_opt_MutsU64<'a, T>(s: &mut Src<'a, T>) -> Option<&'a mut [u64]> { if s.some() { Some(mk_MutsU64(s)) } else { None } }
fn mk_MutsU64<'a, T>(s: &mut Src<'a, T>) -> &'a mut [u64] { { let all: Vec<u64> = (0..s.count()).map(|_| s.next()).collect(); keep(Vec::leak(all)) } }
fn mk_opt_pair_MutsU64_u64<'a, T>(s: &mut Src<'a, T>) -> Option<(&'a mut [u64], u64)> { if s.some() { Some(mk_pair_MutsU64_u64(s)) } else { None } }
fn mk_pair_MutsU64_u64<'a, T>(s: &mut Src<'a, T>) -> (&'a mut [u64], u64) { (mk_MutsU64(s), mk_u64(s)) }
fn mk_opt_pair_u64_MutsU64<'a, T>(s: &mut Src<'a, T>) -> Option<(u64, &'a mut [u64])> { if s.some() { Some(mk_pair_u64_MutsU64(s)) } else { None } }
fn mk_pair_u64_MutsU64<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a mut [u64]) { (mk_u64(s), mk_MutsU64(s)) }
fn mk_vec_opt_u64<T>(s: &mut Src<'_, T>) -> Vec<Option<u64>> { (0..s.count()).map(|_| mk_opt_u64(s)).collect() }
fn sh_vec_opt_u64<T>(x: Vec<Option<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_opt_u64(y, o) } }
fn mk_box_opt_u64<T>(s: &mut Src<'_, T>) -> Box<Option<u64>> { Box::new(mk_opt_u64(s)) }
fn sh_box_opt_u64<T>(x: Box<Option<u64>>, o: &mut Out<T>) { sh_opt_u64(*x, o); }
fn mk_bnd_opt_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Option<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_opt_u64(s)) } else { std::ops::Bound::Excluded(mk_opt_u64(s)) } }
fn sh_bnd_opt_u64<T>(x: std::ops::Bound<Option<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_opt_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_opt_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_res_opt_u64_String<T>(s: &mut Src<'_, T>) -> Result<Option<u64>, String> { if s.some() { Ok(mk_opt_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_opt_u64_String<T>(x: Result<Option<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_opt_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_arr_arr_u64<T>(s: &mut Src<'_, T>) -> [[u64; 2]; 2] { [mk_arr_u64(s), mk_arr_u64(s)] }
fn sh_arr_arr_u64<T>(x: [[u64; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_u64(y, o) } }
fn mk_vec_arr_u64<T>(s: &mut Src<'_, T>) -> Vec<[u64; 2]> { (0..s.count()).map(|_| mk_arr_u64(s)).collect() }
fn sh_vec_arr_u64<T>(x: Vec<[u64; 2]>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_arr_u64(y, o) } }
fn mk_box_arr_u64<T>(s: &mut Src<'_, T>) -> Box<[u64; 2]> { Box::new(mk_arr_u64(s)) }
fn sh_box_arr_u64<T>(x: Box<[u64; 2]>, o: &mut Out<T>) { sh_arr_u64(*x, o); }
fn mk_bnd_arr_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<[u64; 2]> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_arr_u64(s)) } else { std::ops::Bound::Excluded(mk_arr_u64(s)) } }
fn sh_bnd_arr_u64<T>(x: std::ops::Bound<[u64; 2]>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_arr_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_arr_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_opt_vec_u64<T>(s: &mut Src<'_, T>) -> Option<Vec<u64>> { if s.some() { Some(mk_vec_u64(s)) } else { None } }
fn sh_opt_vec_u64<T>(x: Option<Vec<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_vec_u64(y, o) } None => o.say("none") } }
fn mk_arr_vec_u64<T>(s: &mut Src<'_, T>) -> [Vec<u64>; 2] { [mk_vec_u64(s), mk_vec_u64(s)] }
fn sh_arr_vec_u64<T>(x: [Vec<u64>; 2], o: &mut Out<T>) { for y in x { sh_vec_u64(y, o) } }
fn mk_vec_vec_u64<T>(s: &mut Src<'_, T>) -> Vec<Vec<u64>> { (0..s.count()).map(|_| mk_vec_u64(s)).collect() }
fn sh_vec_vec_u64<T>(x: Vec<Vec<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_vec_u64(y, o) } }
fn mk_box_vec_u64<T>(s: &mut Src<'_, T>) -> Box<Vec<u64>> { Box::new(mk_vec_u64(s)) }
fn sh_box_vec_u64<T>(x: Box<Vec<u64>>, o: &mut Out<T>) { sh_vec_u64(*x, o); }
fn mk_opt_box_u64<T>(s: &mut Src<'_, T>) -> Option<Box<u64>> { if s.some() { Some(mk_box_u64(s)) } else { None } }
fn sh_opt_box_u64<T>(x: Option<Box<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_box_u64(y, o) } None => o.say("none") } }
fn mk_arr_box_u64<T>(s: &mut Src<'_, T>) -> [Box<u64>; 2] { [mk_box_u64(s), mk_box_u64(s)] }
fn sh_arr_box_u64<T>(x: [Box<u64>; 2], o: &mut Out<T>) { for y in x { sh_box_u64(y, o) } }
fn mk_vec_box_u64<T>(s: &mut Src<'_, T>) -> Vec<Box<u64>> { (0..s.count()).map(|_| mk_box_u64(s)).collect() }
fn sh_vec_box_u64<T>(x: Vec<Box<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_box_u64(y, o) } }
fn mk_box_box_u64<T>(s: &mut Src<'_, T>) -> Box<Box<u64>> { Box::new(mk_box_u64(s)) }
fn sh_box_box_u64<T>(x: Box<Box<u64>>, o: &mut Out<T>) { sh_box_u64(*x, o); }
fn mk_bnd_box_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Box<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_box_u64(s)) } else { std::ops::Bound::Excluded(mk_box_u64(s)) } }
fn sh_bnd_box_u64<T>(x: std::ops::Bound<Box<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_box_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_box_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_opt_bnd_u64<T>(s: &mut Src<'_, T>) -> Option<std::ops::Bound<u64>> { if s.some() { Some(mk_bnd_u64(s)) } else { None } }
fn sh_opt_bnd_u64<T>(x: Option<std::ops::Bound<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_bnd_u64(y, o) } None => o.say("none") } }
fn mk_arr_bnd_u64<T>(s: &mut Src<'_, T>) -> [std::ops::Bound<u64>; 2] { [mk_bnd_u64(s), mk_bnd_u64(s)] }
fn sh_arr_bnd_u64<T>(x: [std::ops::Bound<u64>; 2], o: &mut Out<T>) { for y in x { sh_bnd_u64(y, o) } }
fn mk_vec_bnd_u64<T>(s: &mut Src<'_, T>) -> Vec<std::ops::Bound<u64>> { (0..s.count()).map(|_| mk_bnd_u64(s)).collect() }
fn sh_vec_bnd_u64<T>(x: Vec<std::ops::Bound<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_bnd_u64(y, o) } }
fn mk_box_bnd_u64<T>(s: &mut Src<'_, T>) -> Box<std::ops::Bound<u64>> { Box::new(mk_bnd_u64(s)) }
fn sh_box_bnd_u64<T>(x: Box<std::ops::Bound<u64>>, o: &mut Out<T>) { sh_bnd_u64(*x, o); }
fn mk_bnd_bnd_u64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::ops::Bound<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_bnd_u64(s)) } else { std::ops::Bound::Excluded(mk_bnd_u64(s)) } }
fn sh_bnd_bnd_u64<T>(x: std::ops::Bound<std::ops::Bound<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_bnd_u64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_bnd_u64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_arr_res_u64_String<T>(s: &mut Src<'_, T>) -> [Result<u64, String>; 2] { [mk_res_u64_String(s), mk_res_u64_String(s)] }
fn sh_arr_res_u64_String<T>(x: [Result<u64, String>; 2], o: &mut Out<T>) { for y in x { sh_res_u64_String(y, o) } }
fn mk_res_res_u64_String_String<T>(s: &mut Src<'_, T>) -> Result<Result<u64, String>, String> { if s.some() { Ok(mk_res_u64_String(s)) } else { Err(mk_String(s)) } }
fn sh_res_res_u64_String_String<T>(x: Result<Result<u64, String>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_res_u64_String(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_arr_pair_bool_u64<T>(s: &mut Src<'_, T>) -> [(bool, u64); 2] { [mk_pair_bool_u64(s), mk_pair_bool_u64(s)] }
fn sh_arr_pair_bool_u64<T>(x: [(bool, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_bool_u64(y, o) } }
fn mk_pair_opt_char_u64<T>(s: &mut Src<'_, T>) -> (Option<char>, u64) { (mk_opt_char(s), mk_u64(s)) }
fn sh_pair_opt_char_u64<T>(x: (Option<char>, u64), o: &mut Out<T>) { sh_opt_char(x.0, o); sh_u64(x.1, o); }
fn mk_opt_char<T>(s: &mut Src<'_, T>) -> Option<char> { if s.some() { Some(mk_char(s)) } else { None } }
fn sh_opt_char<T>(x: Option<char>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_char(y, o) } None => o.say("none") } }
fn mk_pair_box_char_u64<T>(s: &mut Src<'_, T>) -> (Box<char>, u64) { (mk_box_char(s), mk_u64(s)) }
fn sh_pair_box_char_u64<T>(x: (Box<char>, u64), o: &mut Out<T>) { sh_box_char(x.0, o); sh_u64(x.1, o); }
fn mk_box_char<T>(s: &mut Src<'_, T>) -> Box<char> { Box::new(mk_char(s)) }
fn sh_box_char<T>(x: Box<char>, o: &mut Out<T>) { sh_char(*x, o); }
fn mk_pair_bnd_char_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<char>, u64) { (mk_bnd_char(s), mk_u64(s)) }
fn sh_pair_bnd_char_u64<T>(x: (std::ops::Bound<char>, u64), o: &mut Out<T>) { sh_bnd_char(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_char<T>(s: &mut Src<'_, T>) -> std::ops::Bound<char> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_char(s)) } else { std::ops::Bound::Excluded(mk_char(s)) } }
fn sh_bnd_char<T>(x: std::ops::Bound<char>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_char(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_char(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_res_char_String_u64<T>(s: &mut Src<'_, T>) -> (Result<char, String>, u64) { (mk_res_char_String(s), mk_u64(s)) }
fn sh_pair_res_char_String_u64<T>(x: (Result<char, String>, u64), o: &mut Out<T>) { sh_res_char_String(x.0, o); sh_u64(x.1, o); }
fn mk_pair_opt_f64_u64<T>(s: &mut Src<'_, T>) -> (Option<f64>, u64) { (mk_opt_f64(s), mk_u64(s)) }
fn sh_pair_opt_f64_u64<T>(x: (Option<f64>, u64), o: &mut Out<T>) { sh_opt_f64(x.0, o); sh_u64(x.1, o); }
fn mk_opt_f64<T>(s: &mut Src<'_, T>) -> Option<f64> { if s.some() { Some(mk_f64(s)) } else { None } }
fn sh_opt_f64<T>(x: Option<f64>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_f64(y, o) } None => o.say("none") } }
fn mk_pair_arr_f64_u64<T>(s: &mut Src<'_, T>) -> ([f64; 2], u64) { (mk_arr_f64(s), mk_u64(s)) }
fn sh_pair_arr_f64_u64<T>(x: ([f64; 2], u64), o: &mut Out<T>) { sh_arr_f64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_f64<T>(s: &mut Src<'_, T>) -> [f64; 2] { [mk_f64(s), mk_f64(s)] }
fn sh_arr_f64<T>(x: [f64; 2], o: &mut Out<T>) { for y in x { sh_f64(y, o) } }
fn mk_pair_vec_f64_u64<T>(s: &mut Src<'_, T>) -> (Vec<f64>, u64) { (mk_vec_f64(s), mk_u64(s)) }
fn sh_pair_vec_f64_u64<T>(x: (Vec<f64>, u64), o: &mut Out<T>) { sh_vec_f64(x.0, o); sh_u64(x.1, o); }
fn mk_vec_f64<T>(s: &mut Src<'_, T>) -> Vec<f64> { (0..s.count()).map(|_| mk_f64(s)).collect() }
fn sh_vec_f64<T>(x: Vec<f64>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_f64(y, o) } }
fn mk_pair_vec_unit_u64<T>(s: &mut Src<'_, T>) -> (Vec<()>, u64) { (mk_vec_unit(s), mk_u64(s)) }
fn sh_pair_vec_unit_u64<T>(x: (Vec<()>, u64), o: &mut Out<T>) { sh_vec_unit(x.0, o); sh_u64(x.1, o); }
fn mk_vec_unit<T>(s: &mut Src<'_, T>) -> Vec<()> { (0..s.count()).map(|_| mk_unit(s)).collect() }
fn sh_vec_unit<T>(x: Vec<()>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_unit(y, o) } }
fn mk_pair_box_unit_u64<T>(s: &mut Src<'_, T>) -> (Box<()>, u64) { (mk_box_unit(s), mk_u64(s)) }
fn sh_pair_box_unit_u64<T>(x: (Box<()>, u64), o: &mut Out<T>) { sh_box_unit(x.0, o); sh_u64(x.1, o); }
fn mk_box_unit<T>(s: &mut Src<'_, T>) -> Box<()> { Box::new(mk_unit(s)) }
fn sh_box_unit<T>(x: Box<()>, o: &mut Out<T>) { sh_unit(*x, o); }
fn mk_pair_bnd_unit_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<()>, u64) { (mk_bnd_unit(s), mk_u64(s)) }
fn sh_pair_bnd_unit_u64<T>(x: (std::ops::Bound<()>, u64), o: &mut Out<T>) { sh_bnd_unit(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_unit<T>(s: &mut Src<'_, T>) -> std::ops::Bound<()> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_unit(s)) } else { std::ops::Bound::Excluded(mk_unit(s)) } }
fn sh_bnd_unit<T>(x: std::ops::Bound<()>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_unit(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_unit(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_vec_Ordering_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::cmp::Ordering>, u64) { (mk_vec_Ordering(s), mk_u64(s)) }
fn sh_pair_vec_Ordering_u64<T>(x: (Vec<std::cmp::Ordering>, u64), o: &mut Out<T>) { sh_vec_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Ordering<T>(s: &mut Src<'_, T>) -> Vec<std::cmp::Ordering> { (0..s.count()).map(|_| mk_Ordering(s)).collect() }
fn sh_vec_Ordering<T>(x: Vec<std::cmp::Ordering>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Ordering(y, o) } }
fn mk_pair_box_Ordering_u64<T>(s: &mut Src<'_, T>) -> (Box<std::cmp::Ordering>, u64) { (mk_box_Ordering(s), mk_u64(s)) }
fn sh_pair_box_Ordering_u64<T>(x: (Box<std::cmp::Ordering>, u64), o: &mut Out<T>) { sh_box_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_box_Ordering<T>(s: &mut Src<'_, T>) -> Box<std::cmp::Ordering> { Box::new(mk_Ordering(s)) }
fn sh_box_Ordering<T>(x: Box<std::cmp::Ordering>, o: &mut Out<T>) { sh_Ordering(*x, o); }
fn mk_pair_bnd_Ordering_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::cmp::Ordering>, u64) { (mk_bnd_Ordering(s), mk_u64(s)) }
fn sh_pair_bnd_Ordering_u64<T>(x: (std::ops::Bound<std::cmp::Ordering>, u64), o: &mut Out<T>) { sh_bnd_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Ordering<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::cmp::Ordering> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Ordering(s)) } else { std::ops::Bound::Excluded(mk_Ordering(s)) } }
fn sh_bnd_Ordering<T>(x: std::ops::Bound<std::cmp::Ordering>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Ordering(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Ordering(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Duration_u64<T>(s: &mut Src<'_, T>) -> ([std::time::Duration; 2], u64) { (mk_arr_Duration(s), mk_u64(s)) }
fn sh_pair_arr_Duration_u64<T>(x: ([std::time::Duration; 2], u64), o: &mut Out<T>) { sh_arr_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Duration<T>(s: &mut Src<'_, T>) -> [std::time::Duration; 2] { [mk_Duration(s), mk_Duration(s)] }
fn sh_arr_Duration<T>(x: [std::time::Duration; 2], o: &mut Out<T>) { for y in x { sh_Duration(y, o) } }
fn mk_pair_vec_Duration_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::time::Duration>, u64) { (mk_vec_Duration(s), mk_u64(s)) }
fn sh_pair_vec_Duration_u64<T>(x: (Vec<std::time::Duration>, u64), o: &mut Out<T>) { sh_vec_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Duration<T>(s: &mut Src<'_, T>) -> Vec<std::time::Duration> { (0..s.count()).map(|_| mk_Duration(s)).collect() }
fn sh_vec_Duration<T>(x: Vec<std::time::Duration>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Duration(y, o) } }
fn mk_pair_box_Duration_u64<T>(s: &mut Src<'_, T>) -> (Box<std::time::Duration>, u64) { (mk_box_Duration(s), mk_u64(s)) }
fn sh_pair_box_Duration_u64<T>(x: (Box<std::time::Duration>, u64), o: &mut Out<T>) { sh_box_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_box_Duration<T>(s: &mut Src<'_, T>) -> Box<std::time::Duration> { Box::new(mk_Duration(s)) }
fn sh_box_Duration<T>(x: Box<std::time::Duration>, o: &mut Out<T>) { sh_Duration(*x, o); }
fn mk_pair_bnd_Duration_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::time::Duration>, u64) { (mk_bnd_Duration(s), mk_u64(s)) }
fn sh_pair_bnd_Duration_u64<T>(x: (std::ops::Bound<std::time::Duration>, u64), o: &mut Out<T>) { sh_bnd_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Duration<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::time::Duration> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Duration(s)) } else { std::ops::Bound::Excluded(mk_Duration(s)) } }
fn sh_bnd_Duration<T>(x: std::ops::Bound<std::time::Duration>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Duration(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Duration(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_opt_String_u64<T>(s: &mut Src<'_, T>) -> (Option<String>, u64) { (mk_opt_String(s), mk_u64(s)) }
fn sh_pair_opt_String_u64<T>(x: (Option<String>, u64), o: &mut Out<T>) { sh_opt_String(x.0, o); sh_u64(x.1, o); }
fn mk_opt_String<T>(s: &mut Src<'_, T>) -> Option<String> { if s.some() { Some(mk_String(s)) } else { None } }
fn sh_opt_String<T>(x: Option<String>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_String(y, o) } None => o.say("none") } }
fn mk_opt_pair_u64_String<T>(s: &mut Src<'_, T>) -> Option<(u64, String)> { if s.some() { Some(mk_pair_u64_String(s)) } else { None } }
fn sh_opt_pair_u64_String<T>(x: Option<(u64, String)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_u64_String(y, o) } None => o.say("none") } }
fn mk_pair_u64_String<T>(s: &mut Src<'_, T>) -> (u64, String) { (mk_u64(s), mk_String(s)) }
fn sh_pair_u64_String<T>(x: (u64, String), o: &mut Out<T>) { sh_u64(x.0, o); sh_String(x.1, o); }
fn mk_pair_arr_String_u64<T>(s: &mut Src<'_, T>) -> ([String; 2], u64) { (mk_arr_String(s), mk_u64(s)) }
fn sh_pair_arr_String_u64<T>(x: ([String; 2], u64), o: &mut Out<T>) { sh_arr_String(x.0, o); sh_u64(x.1, o); }
fn mk_arr_String<T>(s: &mut Src<'_, T>) -> [String; 2] { [mk_String(s), mk_String(s)] }
fn sh_arr_String<T>(x: [String; 2], o: &mut Out<T>) { for y in x { sh_String(y, o) } }
fn mk_pair_vec_String_u64<T>(s: &mut Src<'_, T>) -> (Vec<String>, u64) { (mk_vec_String(s), mk_u64(s)) }
fn sh_pair_vec_String_u64<T>(x: (Vec<String>, u64), o: &mut Out<T>) { sh_vec_String(x.0, o); sh_u64(x.1, o); }
fn mk_vec_String<T>(s: &mut Src<'_, T>) -> Vec<String> { (0..s.count()).map(|_| mk_String(s)).collect() }
fn sh_vec_String<T>(x: Vec<String>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_String(y, o) } }
fn mk_pair_box_String_u64<T>(s: &mut Src<'_, T>) -> (Box<String>, u64) { (mk_box_String(s), mk_u64(s)) }
fn sh_pair_box_String_u64<T>(x: (Box<String>, u64), o: &mut Out<T>) { sh_box_String(x.0, o); sh_u64(x.1, o); }
fn mk_box_String<T>(s: &mut Src<'_, T>) -> Box<String> { Box::new(mk_String(s)) }
fn sh_box_String<T>(x: Box<String>, o: &mut Out<T>) { sh_String(*x, o); }
fn mk_pair_bnd_String_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<String>, u64) { (mk_bnd_String(s), mk_u64(s)) }
fn sh_pair_bnd_String_u64<T>(x: (std::ops::Bound<String>, u64), o: &mut Out<T>) { sh_bnd_String(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_String<T>(s: &mut Src<'_, T>) -> std::ops::Bound<String> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_String(s)) } else { std::ops::Bound::Excluded(mk_String(s)) } }
fn sh_bnd_String<T>(x: std::ops::Bound<String>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_String(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_String(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_res_String_String_u64<T>(s: &mut Src<'_, T>) -> (Result<String, String>, u64) { (mk_res_String_String(s), mk_u64(s)) }
fn sh_pair_res_String_String_u64<T>(x: (Result<String, String>, u64), o: &mut Out<T>) { sh_res_String_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_String_String<T>(s: &mut Src<'_, T>) -> Result<String, String> { if s.some() { Ok(mk_String(s)) } else { Err(mk_String(s)) } }
fn sh_res_String_String<T>(x: Result<String, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_String(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_arr_VecU64_u64<T>(s: &mut Src<'_, T>) -> ([Vec<u64>; 2], u64) { (mk_arr_VecU64(s), mk_u64(s)) }
fn sh_pair_arr_VecU64_u64<T>(x: ([Vec<u64>; 2], u64), o: &mut Out<T>) { sh_arr_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_VecU64<T>(s: &mut Src<'_, T>) -> [Vec<u64>; 2] { [mk_VecU64(s), mk_VecU64(s)] }
fn sh_arr_VecU64<T>(x: [Vec<u64>; 2], o: &mut Out<T>) { for y in x { sh_VecU64(y, o) } }
fn mk_pair_vec_VecU64_u64<T>(s: &mut Src<'_, T>) -> (Vec<Vec<u64>>, u64) { (mk_vec_VecU64(s), mk_u64(s)) }
fn sh_pair_vec_VecU64_u64<T>(x: (Vec<Vec<u64>>, u64), o: &mut Out<T>) { sh_vec_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_vec_VecU64<T>(s: &mut Src<'_, T>) -> Vec<Vec<u64>> { (0..s.count()).map(|_| mk_VecU64(s)).collect() }
fn sh_vec_VecU64<T>(x: Vec<Vec<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_VecU64(y, o) } }
fn mk_pair_box_VecU64_u64<T>(s: &mut Src<'_, T>) -> (Box<Vec<u64>>, u64) { (mk_box_VecU64(s), mk_u64(s)) }
fn sh_pair_box_VecU64_u64<T>(x: (Box<Vec<u64>>, u64), o: &mut Out<T>) { sh_box_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_box_VecU64<T>(s: &mut Src<'_, T>) -> Box<Vec<u64>> { Box::new(mk_VecU64(s)) }
fn sh_box_VecU64<T>(x: Box<Vec<u64>>, o: &mut Out<T>) { sh_VecU64(*x, o); }
fn mk_pair_bnd_VecU64_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<Vec<u64>>, u64) { (mk_bnd_VecU64(s), mk_u64(s)) }
fn sh_pair_bnd_VecU64_u64<T>(x: (std::ops::Bound<Vec<u64>>, u64), o: &mut Out<T>) { sh_bnd_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_VecU64<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Vec<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_VecU64(s)) } else { std::ops::Bound::Excluded(mk_VecU64(s)) } }
fn sh_bnd_VecU64<T>(x: std::ops::Bound<Vec<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_VecU64(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_VecU64(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_VecString_u64<T>(s: &mut Src<'_, T>) -> ([Vec<String>; 2], u64) { (mk_arr_VecString(s), mk_u64(s)) }
fn sh_pair_arr_VecString_u64<T>(x: ([Vec<String>; 2], u64), o: &mut Out<T>) { sh_arr_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_arr_VecString<T>(s: &mut Src<'_, T>) -> [Vec<String>; 2] { [mk_VecString(s), mk_VecString(s)] }
fn sh_arr_VecString<T>(x: [Vec<String>; 2], o: &mut Out<T>) { for y in x { sh_VecString(y, o) } }
fn mk_pair_vec_VecString_u64<T>(s: &mut Src<'_, T>) -> (Vec<Vec<String>>, u64) { (mk_vec_VecString(s), mk_u64(s)) }
fn sh_pair_vec_VecString_u64<T>(x: (Vec<Vec<String>>, u64), o: &mut Out<T>) { sh_vec_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_vec_VecString<T>(s: &mut Src<'_, T>) -> Vec<Vec<String>> { (0..s.count()).map(|_| mk_VecString(s)).collect() }
fn sh_vec_VecString<T>(x: Vec<Vec<String>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_VecString(y, o) } }
fn mk_pair_box_VecString_u64<T>(s: &mut Src<'_, T>) -> (Box<Vec<String>>, u64) { (mk_box_VecString(s), mk_u64(s)) }
fn sh_pair_box_VecString_u64<T>(x: (Box<Vec<String>>, u64), o: &mut Out<T>) { sh_box_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_box_VecString<T>(s: &mut Src<'_, T>) -> Box<Vec<String>> { Box::new(mk_VecString(s)) }
fn sh_box_VecString<T>(x: Box<Vec<String>>, o: &mut Out<T>) { sh_VecString(*x, o); }
fn mk_pair_bnd_VecString_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<Vec<String>>, u64) { (mk_bnd_VecString(s), mk_u64(s)) }
fn sh_pair_bnd_VecString_u64<T>(x: (std::ops::Bound<Vec<String>>, u64), o: &mut Out<T>) { sh_bnd_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_VecString<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Vec<String>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_VecString(s)) } else { std::ops::Bound::Excluded(mk_VecString(s)) } }
fn sh_bnd_VecString<T>(x: std::ops::Bound<Vec<String>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_VecString(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_VecString(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_ArcNums_u64<T>(s: &mut Src<'_, T>) -> ([std::sync::Arc<Vec<u64>>; 2], u64) { (mk_arr_ArcNums(s), mk_u64(s)) }
fn sh_pair_arr_ArcNums_u64<T>(x: ([std::sync::Arc<Vec<u64>>; 2], u64), o: &mut Out<T>) { sh_arr_ArcNums(x.0, o); sh_u64(x.1, o); }
fn mk_arr_ArcNums<T>(s: &mut Src<'_, T>) -> [std::sync::Arc<Vec<u64>>; 2] { [mk_ArcNums(s), mk_ArcNums(s)] }
fn sh_arr_ArcNums<T>(x: [std::sync::Arc<Vec<u64>>; 2], o: &mut Out<T>) { for y in x { sh_ArcNums(y, o) } }
fn mk_pair_vec_ArcNums_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::sync::Arc<Vec<u64>>>, u64) { (mk_vec_ArcNums(s), mk_u64(s)) }
fn sh_pair_vec_ArcNums_u64<T>(x: (Vec<std::sync::Arc<Vec<u64>>>, u64), o: &mut Out<T>) { sh_vec_ArcNums(x.0, o); sh_u64(x.1, o); }
fn mk_vec_ArcNums<T>(s: &mut Src<'_, T>) -> Vec<std::sync::Arc<Vec<u64>>> { (0..s.count()).map(|_| mk_ArcNums(s)).collect() }
fn sh_vec_ArcNums<T>(x: Vec<std::sync::Arc<Vec<u64>>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_ArcNums(y, o) } }
fn mk_pair_box_ArcNums_u64<T>(s: &mut Src<'_, T>) -> (Box<std::sync::Arc<Vec<u64>>>, u64) { (mk_box_ArcNums(s), mk_u64(s)) }
fn sh_pair_box_ArcNums_u64<T>(x: (Box<std::sync::Arc<Vec<u64>>>, u64), o: &mut Out<T>) { sh_box_ArcNums(x.0, o); sh_u64(x.1, o); }
fn mk_box_ArcNums<T>(s: &mut Src<'_, T>) -> Box<std::sync::Arc<Vec<u64>>> { Box::new(mk_ArcNums(s)) }
fn sh_box_ArcNums<T>(x: Box<std::sync::Arc<Vec<u64>>>, o: &mut Out<T>) { sh_ArcNums(*x, o); }
fn mk_pair_bnd_ArcNums_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::sync::Arc<Vec<u64>>>, u64) { (mk_bnd_ArcNums(s), mk_u64(s)) }
fn sh_pair_bnd_ArcNums_u64<T>(x: (std::ops::Bound<std::sync::Arc<Vec<u64>>>, u64), o: &mut Out<T>) { sh_bnd_ArcNums(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_ArcNums<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::sync::Arc<Vec<u64>>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_ArcNums(s)) } else { std::ops::Bound::Excluded(mk_ArcNums(s)) } }
fn sh_bnd_ArcNums<T>(x: std::ops::Bound<std::sync::Arc<Vec<u64>>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_ArcNums(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_ArcNums(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Keyed_u64<T>(s: &mut Src<'_, T>) -> ([std::collections::BTreeMap<[u8; 2], u64>; 2], u64) { (mk_arr_Keyed(s), mk_u64(s)) }
fn sh_pair_arr_Keyed_u64<T>(x: ([std::collections::BTreeMap<[u8; 2], u64>; 2], u64), o: &mut Out<T>) { sh_arr_Keyed(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Keyed<T>(s: &mut Src<'_, T>) -> [std::collections::BTreeMap<[u8; 2], u64>; 2] { [mk_Keyed(s), mk_Keyed(s)] }
fn sh_arr_Keyed<T>(x: [std::collections::BTreeMap<[u8; 2], u64>; 2], o: &mut Out<T>) { for y in x { sh_Keyed(y, o) } }
fn mk_pair_vec_Keyed_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::collections::BTreeMap<[u8; 2], u64>>, u64) { (mk_vec_Keyed(s), mk_u64(s)) }
fn sh_pair_vec_Keyed_u64<T>(x: (Vec<std::collections::BTreeMap<[u8; 2], u64>>, u64), o: &mut Out<T>) { sh_vec_Keyed(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Keyed<T>(s: &mut Src<'_, T>) -> Vec<std::collections::BTreeMap<[u8; 2], u64>> { (0..s.count()).map(|_| mk_Keyed(s)).collect() }
fn sh_vec_Keyed<T>(x: Vec<std::collections::BTreeMap<[u8; 2], u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Keyed(y, o) } }
fn mk_pair_box_Keyed_u64<T>(s: &mut Src<'_, T>) -> (Box<std::collections::BTreeMap<[u8; 2], u64>>, u64) { (mk_box_Keyed(s), mk_u64(s)) }
fn sh_pair_box_Keyed_u64<T>(x: (Box<std::collections::BTreeMap<[u8; 2], u64>>, u64), o: &mut Out<T>) { sh_box_Keyed(x.0, o); sh_u64(x.1, o); }
fn mk_box_Keyed<T>(s: &mut Src<'_, T>) -> Box<std::collections::BTreeMap<[u8; 2], u64>> { Box::new(mk_Keyed(s)) }
fn sh_box_Keyed<T>(x: Box<std::collections::BTreeMap<[u8; 2], u64>>, o: &mut Out<T>) { sh_Keyed(*x, o); }
fn mk_pair_bnd_Keyed_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::collections::BTreeMap<[u8; 2], u64>>, u64) { (mk_bnd_Keyed(s), mk_u64(s)) }
fn sh_pair_bnd_Keyed_u64<T>(x: (std::ops::Bound<std::collections::BTreeMap<[u8; 2], u64>>, u64), o: &mut Out<T>) { sh_bnd_Keyed(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Keyed<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::collections::BTreeMap<[u8; 2], u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Keyed(s)) } else { std::ops::Bound::Excluded(mk_Keyed(s)) } }
fn sh_bnd_Keyed<T>(x: std::ops::Bound<std::collections::BTreeMap<[u8; 2], u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Keyed(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Keyed(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Plain_u64<T>(s: &mut Src<'_, T>) -> ([Plain; 2], u64) { (mk_arr_Plain(s), mk_u64(s)) }
fn sh_pair_arr_Plain_u64<T>(x: ([Plain; 2], u64), o: &mut Out<T>) { sh_arr_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Plain<T>(s: &mut Src<'_, T>) -> [Plain; 2] { [mk_Plain(s), mk_Plain(s)] }
fn sh_arr_Plain<T>(x: [Plain; 2], o: &mut Out<T>) { for y in x { sh_Plain(y, o) } }
fn mk_pair_vec_Plain_u64<T>(s: &mut Src<'_, T>) -> (Vec<Plain>, u64) { (mk_vec_Plain(s), mk_u64(s)) }
fn sh_pair_vec_Plain_u64<T>(x: (Vec<Plain>, u64), o: &mut Out<T>) { sh_vec_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Plain<T>(s: &mut Src<'_, T>) -> Vec<Plain> { (0..s.count()).map(|_| mk_Plain(s)).collect() }
fn sh_vec_Plain<T>(x: Vec<Plain>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Plain(y, o) } }
fn mk_pair_box_Plain_u64<T>(s: &mut Src<'_, T>) -> (Box<Plain>, u64) { (mk_box_Plain(s), mk_u64(s)) }
fn sh_pair_box_Plain_u64<T>(x: (Box<Plain>, u64), o: &mut Out<T>) { sh_box_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_box_Plain<T>(s: &mut Src<'_, T>) -> Box<Plain> { Box::new(mk_Plain(s)) }
fn sh_box_Plain<T>(x: Box<Plain>, o: &mut Out<T>) { sh_Plain(*x, o); }
fn mk_pair_bnd_Plain_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<Plain>, u64) { (mk_bnd_Plain(s), mk_u64(s)) }
fn sh_pair_bnd_Plain_u64<T>(x: (std::ops::Bound<Plain>, u64), o: &mut Out<T>) { sh_bnd_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Plain<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Plain> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Plain(s)) } else { std::ops::Bound::Excluded(mk_Plain(s)) } }
fn sh_bnd_Plain<T>(x: std::ops::Bound<Plain>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Plain(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Plain(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Owned_u64<T>(s: &mut Src<'_, T>) -> ([Owned; 2], u64) { (mk_arr_Owned(s), mk_u64(s)) }
fn sh_pair_arr_Owned_u64<T>(x: ([Owned; 2], u64), o: &mut Out<T>) { sh_arr_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Owned<T>(s: &mut Src<'_, T>) -> [Owned; 2] { [mk_Owned(s), mk_Owned(s)] }
fn sh_arr_Owned<T>(x: [Owned; 2], o: &mut Out<T>) { for y in x { sh_Owned(y, o) } }
fn mk_pair_vec_Owned_u64<T>(s: &mut Src<'_, T>) -> (Vec<Owned>, u64) { (mk_vec_Owned(s), mk_u64(s)) }
fn sh_pair_vec_Owned_u64<T>(x: (Vec<Owned>, u64), o: &mut Out<T>) { sh_vec_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Owned<T>(s: &mut Src<'_, T>) -> Vec<Owned> { (0..s.count()).map(|_| mk_Owned(s)).collect() }
fn sh_vec_Owned<T>(x: Vec<Owned>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Owned(y, o) } }
fn mk_pair_box_Owned_u64<T>(s: &mut Src<'_, T>) -> (Box<Owned>, u64) { (mk_box_Owned(s), mk_u64(s)) }
fn sh_pair_box_Owned_u64<T>(x: (Box<Owned>, u64), o: &mut Out<T>) { sh_box_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_box_Owned<T>(s: &mut Src<'_, T>) -> Box<Owned> { Box::new(mk_Owned(s)) }
fn sh_box_Owned<T>(x: Box<Owned>, o: &mut Out<T>) { sh_Owned(*x, o); }
fn mk_pair_bnd_Owned_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<Owned>, u64) { (mk_bnd_Owned(s), mk_u64(s)) }
fn sh_pair_bnd_Owned_u64<T>(x: (std::ops::Bound<Owned>, u64), o: &mut Out<T>) { sh_bnd_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Owned<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Owned> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Owned(s)) } else { std::ops::Bound::Excluded(mk_Owned(s)) } }
fn sh_bnd_Owned<T>(x: std::ops::Bound<Owned>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Owned(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Owned(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Enum_u64<T>(s: &mut Src<'_, T>) -> ([Enum; 2], u64) { (mk_arr_Enum(s), mk_u64(s)) }
fn sh_pair_arr_Enum_u64<T>(x: ([Enum; 2], u64), o: &mut Out<T>) { sh_arr_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Enum<T>(s: &mut Src<'_, T>) -> [Enum; 2] { [mk_Enum(s), mk_Enum(s)] }
fn sh_arr_Enum<T>(x: [Enum; 2], o: &mut Out<T>) { for y in x { sh_Enum(y, o) } }
fn mk_pair_vec_Enum_u64<T>(s: &mut Src<'_, T>) -> (Vec<Enum>, u64) { (mk_vec_Enum(s), mk_u64(s)) }
fn sh_pair_vec_Enum_u64<T>(x: (Vec<Enum>, u64), o: &mut Out<T>) { sh_vec_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Enum<T>(s: &mut Src<'_, T>) -> Vec<Enum> { (0..s.count()).map(|_| mk_Enum(s)).collect() }
fn sh_vec_Enum<T>(x: Vec<Enum>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Enum(y, o) } }
fn mk_pair_box_Enum_u64<T>(s: &mut Src<'_, T>) -> (Box<Enum>, u64) { (mk_box_Enum(s), mk_u64(s)) }
fn sh_pair_box_Enum_u64<T>(x: (Box<Enum>, u64), o: &mut Out<T>) { sh_box_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_box_Enum<T>(s: &mut Src<'_, T>) -> Box<Enum> { Box::new(mk_Enum(s)) }
fn sh_box_Enum<T>(x: Box<Enum>, o: &mut Out<T>) { sh_Enum(*x, o); }
fn mk_pair_bnd_Enum_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<Enum>, u64) { (mk_bnd_Enum(s), mk_u64(s)) }
fn sh_pair_bnd_Enum_u64<T>(x: (std::ops::Bound<Enum>, u64), o: &mut Out<T>) { sh_bnd_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Enum<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Enum> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Enum(s)) } else { std::ops::Bound::Excluded(mk_Enum(s)) } }
fn sh_bnd_Enum<T>(x: std::ops::Bound<Enum>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Enum(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Enum(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_vec_Copied_u64<T>(s: &mut Src<'_, T>) -> (Vec<Copied>, u64) { (mk_vec_Copied(s), mk_u64(s)) }
fn sh_pair_vec_Copied_u64<T>(x: (Vec<Copied>, u64), o: &mut Out<T>) { sh_vec_Copied(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Copied<T>(s: &mut Src<'_, T>) -> Vec<Copied> { (0..s.count()).map(|_| mk_Copied(s)).collect() }
fn sh_vec_Copied<T>(x: Vec<Copied>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Copied(y, o) } }
fn mk_pair_box_Copied_u64<T>(s: &mut Src<'_, T>) -> (Box<Copied>, u64) { (mk_box_Copied(s), mk_u64(s)) }
fn sh_pair_box_Copied_u64<T>(x: (Box<Copied>, u64), o: &mut Out<T>) { sh_box_Copied(x.0, o); sh_u64(x.1, o); }
fn mk_box_Copied<T>(s: &mut Src<'_, T>) -> Box<Copied> { Box::new(mk_Copied(s)) }
fn sh_box_Copied<T>(x: Box<Copied>, o: &mut Out<T>) { sh_Copied(*x, o); }
fn mk_pair_vec_Tag_u64<T>(s: &mut Src<'_, T>) -> (Vec<Tag<T>>, u64) { (mk_vec_Tag(s), mk_u64(s)) }
fn sh_pair_vec_Tag_u64<T>(x: (Vec<Tag<T>>, u64), o: &mut Out<T>) { sh_vec_Tag(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Tag<T>(s: &mut Src<'_, T>) -> Vec<Tag<T>> { (0..s.count()).map(|_| mk_Tag(s)).collect() }
fn sh_vec_Tag<T>(x: Vec<Tag<T>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Tag(y, o) } }
fn mk_pair_box_Tag_u64<T>(s: &mut Src<'_, T>) -> (Box<Tag<T>>, u64) { (mk_box_Tag(s), mk_u64(s)) }
fn sh_pair_box_Tag_u64<T>(x: (Box<Tag<T>>, u64), o: &mut Out<T>) { sh_box_Tag(x.0, o); sh_u64(x.1, o); }
fn mk_box_Tag<T>(s: &mut Src<'_, T>) -> Box<Tag<T>> { Box::new(mk_Tag(s)) }
fn sh_box_Tag<T>(x: Box<Tag<T>>, o: &mut Out<T>) { sh_Tag(*x, o); }
fn mk_pair_vec_Obj_u64<T>(s: &mut Src<'_, T>) -> (Vec<Obj>, u64) { (mk_vec_Obj(s), mk_u64(s)) }
fn sh_pair_vec_Obj_u64<T>(x: (Vec<Obj>, u64), o: &mut Out<T>) { sh_vec_Obj(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Obj<T>(s: &mut Src<'_, T>) -> Vec<Obj> { (0..s.count()).map(|_| mk_Obj(s)).collect() }
fn sh_vec_Obj<T>(x: Vec<Obj>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Obj(y, o) } }
fn mk_pair_box_Obj_u64<T>(s: &mut Src<'_, T>) -> (Box<Obj>, u64) { (mk_box_Obj(s), mk_u64(s)) }
fn sh_pair_box_Obj_u64<T>(x: (Box<Obj>, u64), o: &mut Out<T>) { sh_box_Obj(x.0, o); sh_u64(x.1, o); }
fn mk_box_Obj<T>(s: &mut Src<'_, T>) -> Box<Obj> { Box::new(mk_Obj(s)) }
fn sh_box_Obj<T>(x: Box<Obj>, o: &mut Out<T>) { sh_Obj(*x, o); }
fn mk_pair_arr_NonZero_u64<T>(s: &mut Src<'_, T>) -> ([std::num::NonZero<u32>; 2], u64) { (mk_arr_NonZero(s), mk_u64(s)) }
fn sh_pair_arr_NonZero_u64<T>(x: ([std::num::NonZero<u32>; 2], u64), o: &mut Out<T>) { sh_arr_NonZero(x.0, o); sh_u64(x.1, o); }
fn mk_arr_NonZero<T>(s: &mut Src<'_, T>) -> [std::num::NonZero<u32>; 2] { [mk_NonZero(s), mk_NonZero(s)] }
fn sh_arr_NonZero<T>(x: [std::num::NonZero<u32>; 2], o: &mut Out<T>) { for y in x { sh_NonZero(y, o) } }
fn mk_pair_vec_NonZero_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::num::NonZero<u32>>, u64) { (mk_vec_NonZero(s), mk_u64(s)) }
fn sh_pair_vec_NonZero_u64<T>(x: (Vec<std::num::NonZero<u32>>, u64), o: &mut Out<T>) { sh_vec_NonZero(x.0, o); sh_u64(x.1, o); }
fn mk_vec_NonZero<T>(s: &mut Src<'_, T>) -> Vec<std::num::NonZero<u32>> { (0..s.count()).map(|_| mk_NonZero(s)).collect() }
fn sh_vec_NonZero<T>(x: Vec<std::num::NonZero<u32>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_NonZero(y, o) } }
fn mk_pair_box_NonZero_u64<T>(s: &mut Src<'_, T>) -> (Box<std::num::NonZero<u32>>, u64) { (mk_box_NonZero(s), mk_u64(s)) }
fn sh_pair_box_NonZero_u64<T>(x: (Box<std::num::NonZero<u32>>, u64), o: &mut Out<T>) { sh_box_NonZero(x.0, o); sh_u64(x.1, o); }
fn mk_box_NonZero<T>(s: &mut Src<'_, T>) -> Box<std::num::NonZero<u32>> { Box::new(mk_NonZero(s)) }
fn sh_box_NonZero<T>(x: Box<std::num::NonZero<u32>>, o: &mut Out<T>) { sh_NonZero(*x, o); }
fn mk_pair_bnd_NonZero_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::num::NonZero<u32>>, u64) { (mk_bnd_NonZero(s), mk_u64(s)) }
fn sh_pair_bnd_NonZero_u64<T>(x: (std::ops::Bound<std::num::NonZero<u32>>, u64), o: &mut Out<T>) { sh_bnd_NonZero(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_NonZero<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::num::NonZero<u32>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_NonZero(s)) } else { std::ops::Bound::Excluded(mk_NonZero(s)) } }
fn sh_bnd_NonZero<T>(x: std::ops::Bound<std::num::NonZero<u32>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_NonZero(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_NonZero(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Range_u64<T>(s: &mut Src<'_, T>) -> ([std::ops::Range<u64>; 2], u64) { (mk_arr_Range(s), mk_u64(s)) }
fn sh_pair_arr_Range_u64<T>(x: ([std::ops::Range<u64>; 2], u64), o: &mut Out<T>) { sh_arr_Range(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Range<T>(s: &mut Src<'_, T>) -> [std::ops::Range<u64>; 2] { [mk_Range(s), mk_Range(s)] }
fn sh_arr_Range<T>(x: [std::ops::Range<u64>; 2], o: &mut Out<T>) { for y in x { sh_Range(y, o) } }
fn mk_pair_vec_Range_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::ops::Range<u64>>, u64) { (mk_vec_Range(s), mk_u64(s)) }
fn sh_pair_vec_Range_u64<T>(x: (Vec<std::ops::Range<u64>>, u64), o: &mut Out<T>) { sh_vec_Range(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Range<T>(s: &mut Src<'_, T>) -> Vec<std::ops::Range<u64>> { (0..s.count()).map(|_| mk_Range(s)).collect() }
fn sh_vec_Range<T>(x: Vec<std::ops::Range<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Range(y, o) } }
fn mk_pair_box_Range_u64<T>(s: &mut Src<'_, T>) -> (Box<std::ops::Range<u64>>, u64) { (mk_box_Range(s), mk_u64(s)) }
fn sh_pair_box_Range_u64<T>(x: (Box<std::ops::Range<u64>>, u64), o: &mut Out<T>) { sh_box_Range(x.0, o); sh_u64(x.1, o); }
fn mk_box_Range<T>(s: &mut Src<'_, T>) -> Box<std::ops::Range<u64>> { Box::new(mk_Range(s)) }
fn sh_box_Range<T>(x: Box<std::ops::Range<u64>>, o: &mut Out<T>) { sh_Range(*x, o); }
fn mk_pair_bnd_Range_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::ops::Range<u64>>, u64) { (mk_bnd_Range(s), mk_u64(s)) }
fn sh_pair_bnd_Range_u64<T>(x: (std::ops::Bound<std::ops::Range<u64>>, u64), o: &mut Out<T>) { sh_bnd_Range(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Range<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::ops::Range<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Range(s)) } else { std::ops::Bound::Excluded(mk_Range(s)) } }
fn sh_bnd_Range<T>(x: std::ops::Bound<std::ops::Range<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Range(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Range(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_U128_u64<T>(s: &mut Src<'_, T>) -> ([u128; 2], u64) { (mk_arr_U128(s), mk_u64(s)) }
fn sh_pair_arr_U128_u64<T>(x: ([u128; 2], u64), o: &mut Out<T>) { sh_arr_U128(x.0, o); sh_u64(x.1, o); }
fn mk_arr_U128<T>(s: &mut Src<'_, T>) -> [u128; 2] { [mk_U128(s), mk_U128(s)] }
fn sh_arr_U128<T>(x: [u128; 2], o: &mut Out<T>) { for y in x { sh_U128(y, o) } }
fn mk_pair_vec_U128_u64<T>(s: &mut Src<'_, T>) -> (Vec<u128>, u64) { (mk_vec_U128(s), mk_u64(s)) }
fn sh_pair_vec_U128_u64<T>(x: (Vec<u128>, u64), o: &mut Out<T>) { sh_vec_U128(x.0, o); sh_u64(x.1, o); }
fn mk_vec_U128<T>(s: &mut Src<'_, T>) -> Vec<u128> { (0..s.count()).map(|_| mk_U128(s)).collect() }
fn sh_vec_U128<T>(x: Vec<u128>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_U128(y, o) } }
fn mk_pair_box_U128_u64<T>(s: &mut Src<'_, T>) -> (Box<u128>, u64) { (mk_box_U128(s), mk_u64(s)) }
fn sh_pair_box_U128_u64<T>(x: (Box<u128>, u64), o: &mut Out<T>) { sh_box_U128(x.0, o); sh_u64(x.1, o); }
fn mk_box_U128<T>(s: &mut Src<'_, T>) -> Box<u128> { Box::new(mk_U128(s)) }
fn sh_box_U128<T>(x: Box<u128>, o: &mut Out<T>) { sh_U128(*x, o); }
fn mk_pair_bnd_U128_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<u128>, u64) { (mk_bnd_U128(s), mk_u64(s)) }
fn sh_pair_bnd_U128_u64<T>(x: (std::ops::Bound<u128>, u64), o: &mut Out<T>) { sh_bnd_U128(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_U128<T>(s: &mut Src<'_, T>) -> std::ops::Bound<u128> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_U128(s)) } else { std::ops::Bound::Excluded(mk_U128(s)) } }
fn sh_bnd_U128<T>(x: std::ops::Bound<u128>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_U128(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_U128(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Ip_u64<T>(s: &mut Src<'_, T>) -> ([std::net::IpAddr; 2], u64) { (mk_arr_Ip(s), mk_u64(s)) }
fn sh_pair_arr_Ip_u64<T>(x: ([std::net::IpAddr; 2], u64), o: &mut Out<T>) { sh_arr_Ip(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Ip<T>(s: &mut Src<'_, T>) -> [std::net::IpAddr; 2] { [mk_Ip(s), mk_Ip(s)] }
fn sh_arr_Ip<T>(x: [std::net::IpAddr; 2], o: &mut Out<T>) { for y in x { sh_Ip(y, o) } }
fn mk_pair_vec_Ip_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::net::IpAddr>, u64) { (mk_vec_Ip(s), mk_u64(s)) }
fn sh_pair_vec_Ip_u64<T>(x: (Vec<std::net::IpAddr>, u64), o: &mut Out<T>) { sh_vec_Ip(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Ip<T>(s: &mut Src<'_, T>) -> Vec<std::net::IpAddr> { (0..s.count()).map(|_| mk_Ip(s)).collect() }
fn sh_vec_Ip<T>(x: Vec<std::net::IpAddr>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Ip(y, o) } }
fn mk_pair_box_Ip_u64<T>(s: &mut Src<'_, T>) -> (Box<std::net::IpAddr>, u64) { (mk_box_Ip(s), mk_u64(s)) }
fn sh_pair_box_Ip_u64<T>(x: (Box<std::net::IpAddr>, u64), o: &mut Out<T>) { sh_box_Ip(x.0, o); sh_u64(x.1, o); }
fn mk_box_Ip<T>(s: &mut Src<'_, T>) -> Box<std::net::IpAddr> { Box::new(mk_Ip(s)) }
fn sh_box_Ip<T>(x: Box<std::net::IpAddr>, o: &mut Out<T>) { sh_Ip(*x, o); }
fn mk_pair_bnd_Ip_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::net::IpAddr>, u64) { (mk_bnd_Ip(s), mk_u64(s)) }
fn sh_pair_bnd_Ip_u64<T>(x: (std::ops::Bound<std::net::IpAddr>, u64), o: &mut Out<T>) { sh_bnd_Ip(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Ip<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::net::IpAddr> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Ip(s)) } else { std::ops::Bound::Excluded(mk_Ip(s)) } }
fn sh_bnd_Ip<T>(x: std::ops::Bound<std::net::IpAddr>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Ip(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Ip(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_Whole_u64<T>(s: &mut Src<'_, T>) -> ([std::ops::RangeInclusive<u64>; 2], u64) { (mk_arr_Whole(s), mk_u64(s)) }
fn sh_pair_arr_Whole_u64<T>(x: ([std::ops::RangeInclusive<u64>; 2], u64), o: &mut Out<T>) { sh_arr_Whole(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Whole<T>(s: &mut Src<'_, T>) -> [std::ops::RangeInclusive<u64>; 2] { [mk_Whole(s), mk_Whole(s)] }
fn sh_arr_Whole<T>(x: [std::ops::RangeInclusive<u64>; 2], o: &mut Out<T>) { for y in x { sh_Whole(y, o) } }
fn mk_pair_vec_Whole_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::ops::RangeInclusive<u64>>, u64) { (mk_vec_Whole(s), mk_u64(s)) }
fn sh_pair_vec_Whole_u64<T>(x: (Vec<std::ops::RangeInclusive<u64>>, u64), o: &mut Out<T>) { sh_vec_Whole(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Whole<T>(s: &mut Src<'_, T>) -> Vec<std::ops::RangeInclusive<u64>> { (0..s.count()).map(|_| mk_Whole(s)).collect() }
fn sh_vec_Whole<T>(x: Vec<std::ops::RangeInclusive<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Whole(y, o) } }
fn mk_pair_box_Whole_u64<T>(s: &mut Src<'_, T>) -> (Box<std::ops::RangeInclusive<u64>>, u64) { (mk_box_Whole(s), mk_u64(s)) }
fn sh_pair_box_Whole_u64<T>(x: (Box<std::ops::RangeInclusive<u64>>, u64), o: &mut Out<T>) { sh_box_Whole(x.0, o); sh_u64(x.1, o); }
fn mk_box_Whole<T>(s: &mut Src<'_, T>) -> Box<std::ops::RangeInclusive<u64>> { Box::new(mk_Whole(s)) }
fn sh_box_Whole<T>(x: Box<std::ops::RangeInclusive<u64>>, o: &mut Out<T>) { sh_Whole(*x, o); }
fn mk_pair_bnd_Whole_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::ops::RangeInclusive<u64>>, u64) { (mk_bnd_Whole(s), mk_u64(s)) }
fn sh_pair_bnd_Whole_u64<T>(x: (std::ops::Bound<std::ops::RangeInclusive<u64>>, u64), o: &mut Out<T>) { sh_bnd_Whole(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_Whole<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::ops::RangeInclusive<u64>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_Whole(s)) } else { std::ops::Bound::Excluded(mk_Whole(s)) } }
fn sh_bnd_Whole<T>(x: std::ops::Bound<std::ops::RangeInclusive<u64>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_Whole(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_Whole(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_OsPath_u64<T>(s: &mut Src<'_, T>) -> ([std::path::PathBuf; 2], u64) { (mk_arr_OsPath(s), mk_u64(s)) }
fn sh_pair_arr_OsPath_u64<T>(x: ([std::path::PathBuf; 2], u64), o: &mut Out<T>) { sh_arr_OsPath(x.0, o); sh_u64(x.1, o); }
fn mk_arr_OsPath<T>(s: &mut Src<'_, T>) -> [std::path::PathBuf; 2] { [mk_OsPath(s), mk_OsPath(s)] }
fn sh_arr_OsPath<T>(x: [std::path::PathBuf; 2], o: &mut Out<T>) { for y in x { sh_OsPath(y, o) } }
fn mk_pair_vec_OsPath_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::path::PathBuf>, u64) { (mk_vec_OsPath(s), mk_u64(s)) }
fn sh_pair_vec_OsPath_u64<T>(x: (Vec<std::path::PathBuf>, u64), o: &mut Out<T>) { sh_vec_OsPath(x.0, o); sh_u64(x.1, o); }
fn mk_vec_OsPath<T>(s: &mut Src<'_, T>) -> Vec<std::path::PathBuf> { (0..s.count()).map(|_| mk_OsPath(s)).collect() }
fn sh_vec_OsPath<T>(x: Vec<std::path::PathBuf>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_OsPath(y, o) } }
fn mk_pair_box_OsPath_u64<T>(s: &mut Src<'_, T>) -> (Box<std::path::PathBuf>, u64) { (mk_box_OsPath(s), mk_u64(s)) }
fn sh_pair_box_OsPath_u64<T>(x: (Box<std::path::PathBuf>, u64), o: &mut Out<T>) { sh_box_OsPath(x.0, o); sh_u64(x.1, o); }
fn mk_box_OsPath<T>(s: &mut Src<'_, T>) -> Box<std::path::PathBuf> { Box::new(mk_OsPath(s)) }
fn sh_box_OsPath<T>(x: Box<std::path::PathBuf>, o: &mut Out<T>) { sh_OsPath(*x, o); }
fn mk_pair_bnd_OsPath_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::path::PathBuf>, u64) { (mk_bnd_OsPath(s), mk_u64(s)) }
fn sh_pair_bnd_OsPath_u64<T>(x: (std::ops::Bound<std::path::PathBuf>, u64), o: &mut Out<T>) { sh_bnd_OsPath(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_OsPath<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::path::PathBuf> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_OsPath(s)) } else { std::ops::Bound::Excluded(mk_OsPath(s)) } }
fn sh_bnd_OsPath<T>(x: std::ops::Bound<std::path::PathBuf>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_OsPath(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_OsPath(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_res_PathCow_String_u64<T>(s: &mut Src<'_, T>) -> (Result<std::borrow::Cow<'static, std::path::Path>, String>, u64) { (mk_res_PathCow_String(s), mk_u64(s)) }
fn sh_pair_res_PathCow_String_u64<T>(x: (Result<std::borrow::Cow<'static, std::path::Path>, String>, u64), o: &mut Out<T>) { sh_res_PathCow_String(x.0, o); sh_u64(x.1, o); }
fn mk_pair_arr_T_u64<T>(s: &mut Src<'_, T>) -> ([T; 2], u64) { (mk_arr_T(s), mk_u64(s)) }
fn sh_pair_arr_T_u64<T>(x: ([T; 2], u64), o: &mut Out<T>) { sh_arr_T(x.0, o); sh_u64(x.1, o); }
fn mk_arr_T<T>(s: &mut Src<'_, T>) -> [T; 2] { [mk_T(s), mk_T(s)] }
fn sh_arr_T<T>(x: [T; 2], o: &mut Out<T>) { for y in x { sh_T(y, o) } }
fn mk_pair_box_T_u64<T>(s: &mut Src<'_, T>) -> (Box<T>, u64) { (mk_box_T(s), mk_u64(s)) }
fn sh_pair_box_T_u64<T>(x: (Box<T>, u64), o: &mut Out<T>) { sh_box_T(x.0, o); sh_u64(x.1, o); }
fn mk_box_T<T>(s: &mut Src<'_, T>) -> Box<T> { Box::new(mk_T(s)) }
fn sh_box_T<T>(x: Box<T>, o: &mut Out<T>) { sh_T(*x, o); }
fn mk_pair_bnd_T_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<T>, u64) { (mk_bnd_T(s), mk_u64(s)) }
fn sh_pair_bnd_T_u64<T>(x: (std::ops::Bound<T>, u64), o: &mut Out<T>) { sh_bnd_T(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_T<T>(s: &mut Src<'_, T>) -> std::ops::Bound<T> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_T(s)) } else { std::ops::Bound::Excluded(mk_T(s)) } }
fn sh_bnd_T<T>(x: std::ops::Bound<T>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_T(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_T(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_VecT_u64<T>(s: &mut Src<'_, T>) -> ([Vec<T>; 2], u64) { (mk_arr_VecT(s), mk_u64(s)) }
fn sh_pair_arr_VecT_u64<T>(x: ([Vec<T>; 2], u64), o: &mut Out<T>) { sh_arr_VecT(x.0, o); sh_u64(x.1, o); }
fn mk_arr_VecT<T>(s: &mut Src<'_, T>) -> [Vec<T>; 2] { [mk_VecT(s), mk_VecT(s)] }
fn sh_arr_VecT<T>(x: [Vec<T>; 2], o: &mut Out<T>) { for y in x { sh_VecT(y, o) } }
fn mk_pair_vec_VecT_u64<T>(s: &mut Src<'_, T>) -> (Vec<Vec<T>>, u64) { (mk_vec_VecT(s), mk_u64(s)) }
fn sh_pair_vec_VecT_u64<T>(x: (Vec<Vec<T>>, u64), o: &mut Out<T>) { sh_vec_VecT(x.0, o); sh_u64(x.1, o); }
fn mk_vec_VecT<T>(s: &mut Src<'_, T>) -> Vec<Vec<T>> { (0..s.count()).map(|_| mk_VecT(s)).collect() }
fn sh_vec_VecT<T>(x: Vec<Vec<T>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_VecT(y, o) } }
fn mk_pair_box_VecT_u64<T>(s: &mut Src<'_, T>) -> (Box<Vec<T>>, u64) { (mk_box_VecT(s), mk_u64(s)) }
fn sh_pair_box_VecT_u64<T>(x: (Box<Vec<T>>, u64), o: &mut Out<T>) { sh_box_VecT(x.0, o); sh_u64(x.1, o); }
fn mk_box_VecT<T>(s: &mut Src<'_, T>) -> Box<Vec<T>> { Box::new(mk_VecT(s)) }
fn sh_box_VecT<T>(x: Box<Vec<T>>, o: &mut Out<T>) { sh_VecT(*x, o); }
fn mk_pair_bnd_VecT_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<Vec<T>>, u64) { (mk_bnd_VecT(s), mk_u64(s)) }
fn sh_pair_bnd_VecT_u64<T>(x: (std::ops::Bound<Vec<T>>, u64), o: &mut Out<T>) { sh_bnd_VecT(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_VecT<T>(s: &mut Src<'_, T>) -> std::ops::Bound<Vec<T>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_VecT(s)) } else { std::ops::Bound::Excluded(mk_VecT(s)) } }
fn sh_bnd_VecT<T>(x: std::ops::Bound<Vec<T>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_VecT(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_VecT(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_arr_MapT_u64<T>(s: &mut Src<'_, T>) -> ([std::collections::BTreeMap<u64, T>; 2], u64) { (mk_arr_MapT(s), mk_u64(s)) }
fn sh_pair_arr_MapT_u64<T>(x: ([std::collections::BTreeMap<u64, T>; 2], u64), o: &mut Out<T>) { sh_arr_MapT(x.0, o); sh_u64(x.1, o); }
fn mk_arr_MapT<T>(s: &mut Src<'_, T>) -> [std::collections::BTreeMap<u64, T>; 2] { [mk_MapT(s), mk_MapT(s)] }
fn sh_arr_MapT<T>(x: [std::collections::BTreeMap<u64, T>; 2], o: &mut Out<T>) { for y in x { sh_MapT(y, o) } }
fn mk_pair_vec_MapT_u64<T>(s: &mut Src<'_, T>) -> (Vec<std::collections::BTreeMap<u64, T>>, u64) { (mk_vec_MapT(s), mk_u64(s)) }
fn sh_pair_vec_MapT_u64<T>(x: (Vec<std::collections::BTreeMap<u64, T>>, u64), o: &mut Out<T>) { sh_vec_MapT(x.0, o); sh_u64(x.1, o); }
fn mk_vec_MapT<T>(s: &mut Src<'_, T>) -> Vec<std::collections::BTreeMap<u64, T>> { (0..s.count()).map(|_| mk_MapT(s)).collect() }
fn sh_vec_MapT<T>(x: Vec<std::collections::BTreeMap<u64, T>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_MapT(y, o) } }
fn mk_pair_box_MapT_u64<T>(s: &mut Src<'_, T>) -> (Box<std::collections::BTreeMap<u64, T>>, u64) { (mk_box_MapT(s), mk_u64(s)) }
fn sh_pair_box_MapT_u64<T>(x: (Box<std::collections::BTreeMap<u64, T>>, u64), o: &mut Out<T>) { sh_box_MapT(x.0, o); sh_u64(x.1, o); }
fn mk_box_MapT<T>(s: &mut Src<'_, T>) -> Box<std::collections::BTreeMap<u64, T>> { Box::new(mk_MapT(s)) }
fn sh_box_MapT<T>(x: Box<std::collections::BTreeMap<u64, T>>, o: &mut Out<T>) { sh_MapT(*x, o); }
fn mk_pair_bnd_MapT_u64<T>(s: &mut Src<'_, T>) -> (std::ops::Bound<std::collections::BTreeMap<u64, T>>, u64) { (mk_bnd_MapT(s), mk_u64(s)) }
fn sh_pair_bnd_MapT_u64<T>(x: (std::ops::Bound<std::collections::BTreeMap<u64, T>>, u64), o: &mut Out<T>) { sh_bnd_MapT(x.0, o); sh_u64(x.1, o); }
fn mk_bnd_MapT<T>(s: &mut Src<'_, T>) -> std::ops::Bound<std::collections::BTreeMap<u64, T>> { if !s.some() { std::ops::Bound::Unbounded } else if s.k % 4 < 2 { std::ops::Bound::Included(mk_MapT(s)) } else { std::ops::Bound::Excluded(mk_MapT(s)) } }
fn sh_bnd_MapT<T>(x: std::ops::Bound<std::collections::BTreeMap<u64, T>>, o: &mut Out<T>) { match x { std::ops::Bound::Included(y) => { o.say("from"); sh_MapT(y, o) } std::ops::Bound::Excluded(y) => { o.say("after"); sh_MapT(y, o) } std::ops::Bound::Unbounded => o.say("all") } }
fn mk_pair_vec_Shelf_u64<T>(s: &mut Src<'_, T>) -> (Vec<Shelf<T>>, u64) { (mk_vec_Shelf(s), mk_u64(s)) }
fn sh_pair_vec_Shelf_u64<T>(x: (Vec<Shelf<T>>, u64), o: &mut Out<T>) { sh_vec_Shelf(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Shelf<T>(s: &mut Src<'_, T>) -> Vec<Shelf<T>> { (0..s.count()).map(|_| mk_Shelf(s)).collect() }
fn sh_vec_Shelf<T>(x: Vec<Shelf<T>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Shelf(y, o) } }
fn mk_pair_box_Shelf_u64<T>(s: &mut Src<'_, T>) -> (Box<Shelf<T>>, u64) { (mk_box_Shelf(s), mk_u64(s)) }
fn sh_pair_box_Shelf_u64<T>(x: (Box<Shelf<T>>, u64), o: &mut Out<T>) { sh_box_Shelf(x.0, o); sh_u64(x.1, o); }
fn mk_box_Shelf<T>(s: &mut Src<'_, T>) -> Box<Shelf<T>> { Box::new(mk_Shelf(s)) }
fn sh_box_Shelf<T>(x: Box<Shelf<T>>, o: &mut Out<T>) { sh_Shelf(*x, o); }
fn mk_pair_vec_Roll_u64<T>(s: &mut Src<'_, T>) -> (Vec<Box<Row<T>>>, u64) { (mk_vec_Roll(s), mk_u64(s)) }
fn sh_pair_vec_Roll_u64<T>(x: (Vec<Box<Row<T>>>, u64), o: &mut Out<T>) { sh_vec_Roll(x.0, o); sh_u64(x.1, o); }
fn mk_vec_Roll<T>(s: &mut Src<'_, T>) -> Vec<Box<Row<T>>> { (0..s.count()).map(|_| mk_Roll(s)).collect() }
fn sh_vec_Roll<T>(x: Vec<Box<Row<T>>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Roll(y, o) } }
fn mk_pair_box_Roll_u64<T>(s: &mut Src<'_, T>) -> (Box<Box<Row<T>>>, u64) { (mk_box_Roll(s), mk_u64(s)) }
fn sh_pair_box_Roll_u64<T>(x: (Box<Box<Row<T>>>, u64), o: &mut Out<T>) { sh_box_Roll(x.0, o); sh_u64(x.1, o); }
fn mk_box_Roll<T>(s: &mut Src<'_, T>) -> Box<Box<Row<T>>> { Box::new(mk_Roll(s)) }
fn sh_box_Roll<T>(x: Box<Box<Row<T>>>, o: &mut Out<T>) { sh_Roll(*x, o); }
fn mk_opt_pair_u64_Steps<T>(s: &mut Src<'_, T>) -> Option<(u64, impl Iterator<Item = u64> + use<T>)> { if s.some() { Some(mk_pair_u64_Steps(s)) } else { None } }
fn sh_opt_pair_u64_Steps<T>(x: Option<(u64, impl Iterator<Item = u64>)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_u64_Steps(y, o) } None => o.say("none") } }
fn mk_pair_u64_Steps<T>(s: &mut Src<'_, T>) -> (u64, impl Iterator<Item = u64> + use<T>) { (mk_u64(s), mk_Steps(s)) }
fn sh_pair_u64_Steps<T>(x: (u64, impl Iterator<Item = u64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_Steps(x.1, o); }
fn mk_pair_arr_Steps_u64<T>(s: &mut Src<'_, T>) -> ([impl Iterator<Item = u64> + use<T>; 2], u64) { (mk_arr_Steps(s), mk_u64(s)) }
fn sh_pair_arr_Steps_u64<T>(x: ([impl Iterator<Item = u64>; 2], u64), o: &mut Out<T>) { sh_arr_Steps(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Steps<T>(s: &mut Src<'_, T>) -> [impl Iterator<Item = u64> + use<T>; 2] { [mk_Steps(s), mk_Steps(s)] }
fn sh_arr_Steps<T>(x: [impl Iterator<Item = u64>; 2], o: &mut Out<T>) { for y in x { sh_Steps(y, o) } }
fn mk_opt_pair_u64_Call<T>(s: &mut Src<'_, T>) -> Option<(u64, impl Fn(u64) -> u64 + use<T>)> { if s.some() { Some(mk_pair_u64_Call(s)) } else { None } }
fn sh_opt_pair_u64_Call<T>(x: Option<(u64, impl Fn(u64) -> u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_u64_Call(y, o) } None => o.say("none") } }
fn mk_pair_u64_Call<T>(s: &mut Src<'_, T>) -> (u64, impl Fn(u64) -> u64 + use<T>) { (mk_u64(s), mk_Call(s)) }
fn sh_pair_u64_Call<T>(x: (u64, impl Fn(u64) -> u64), o: &mut Out<T>) { sh_u64(x.0, o); sh_Call(x.1, o); }
fn mk_pair_arr_Call_u64<T>(s: &mut Src<'_, T>) -> ([impl Fn(u64) -> u64 + use<T>; 2], u64) { (mk_arr_Call(s), mk_u64(s)) }
fn sh_pair_arr_Call_u64<T>(x: ([impl Fn(u64) -> u64; 2], u64), o: &mut Out<T>) { sh_arr_Call(x.0, o); sh_u64(x.1, o); }
fn mk_arr_Call<T>(s: &mut Src<'_, T>) -> [impl Fn(u64) -> u64 + use<T>; 2] { [mk_Call(s), mk_Call(s)] }
fn sh_arr_Call<T>(x: [impl Fn(u64) -> u64; 2], o: &mut Out<T>) { for y in x { sh_Call(y, o) } }
fn mk_opt_res_str_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a str, String>> { if s.some() { Some(mk_res_str_String(s)) } else { None } }
fn sh_opt_res_str_String<T>(x: Option<Result<&str, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_str_String(y, o) } None => o.say("none") } }
fn mk_res_str_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a str, String> { if s.some() { Ok(mk_str(s)) } else { Err(mk_String(s)) } }
fn sh_res_str_String<T>(x: Result<&str, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_str(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_vec_SliceU64_u64<'a, T>(s: &mut Src<'a, T>) -> (Vec<&'a [u64]>, u64) { (mk_vec_SliceU64(s), mk_u64(s)) }
fn sh_pair_vec_SliceU64_u64<T>(x: (Vec<&[u64]>, u64), o: &mut Out<T>) { sh_vec_SliceU64(x.0, o); sh_u64(x.1, o); }
fn mk_vec_SliceU64<'a, T>(s: &mut Src<'a, T>) -> Vec<&'a [u64]> { (0..s.count()).map(|_| mk_SliceU64(s)).collect() }
fn sh_vec_SliceU64<T>(x: Vec<&[u64]>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_SliceU64(y, o) } }
fn mk_opt_res_RefT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a T, String>> { if s.some() { Some(mk_res_RefT_String(s)) } else { None } }
fn sh_opt_res_RefT_String<T: Clone>(x: Option<Result<&T, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_RefT_String(y, o) } None => o.say("none") } }
fn mk_res_RefT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a T, String> { if s.some() { Ok(mk_RefT(s)) } else { Err(mk_String(s)) } }
fn sh_res_RefT_String<T: Clone>(x: Result<&T, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_RefT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_SliceT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a [T], String>> { if s.some() { Some(mk_res_SliceT_String(s)) } else { None } }
fn sh_opt_res_SliceT_String<T: Clone>(x: Option<Result<&[T], String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_SliceT_String(y, o) } None => o.say("none") } }
fn mk_res_SliceT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a [T], String> { if s.some() { Ok(mk_SliceT(s)) } else { Err(mk_String(s)) } }
fn sh_res_SliceT_String<T: Clone>(x: Result<&[T], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_SliceT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_Strip_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a Row<T>>, u64) { (mk_opt_Strip(s), mk_u64(s)) }
fn sh_pair_opt_Strip_u64<T: Clone>(x: (Option<&Row<T>>, u64), o: &mut Out<T>) { sh_opt_Strip(x.0, o); sh_u64(x.1, o); }
fn mk_opt_res_Strip_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a Row<T>, String>> { if s.some() { Some(mk_res_Strip_String(s)) } else { None } }
fn sh_opt_res_Strip_String<T: Clone>(x: Option<Result<&Row<T>, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_Strip_String(y, o) } None => o.say("none") } }
fn mk_res_Strip_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a Row<T>, String> { if s.some() { Ok(mk_Strip(s)) } else { Err(mk_String(s)) } }
fn sh_res_Strip_String<T: Clone>(x: Result<&Row<T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Strip(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_RefObj_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a Obj>, u64) { (mk_opt_RefObj(s), mk_u64(s)) }
fn sh_pair_opt_RefObj_u64<T>(x: (Option<&Obj>, u64), o: &mut Out<T>) { sh_opt_RefObj(x.0, o); sh_u64(x.1, o); }
fn mk_opt_res_RefObj_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a Obj, String>> { if s.some() { Some(mk_res_RefObj_String(s)) } else { None } }
fn sh_opt_res_RefObj_String<T>(x: Option<Result<&Obj, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_RefObj_String(y, o) } None => o.say("none") } }
fn mk_res_RefObj_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a Obj, String> { if s.some() { Ok(mk_RefObj(s)) } else { Err(mk_String(s)) } }
fn sh_res_RefObj_String<T>(x: Result<&Obj, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_RefObj(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_opt_MutT_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a mut T>, u64) { (mk_opt_MutT(s), mk_u64(s)) }
fn mk_pair_arr_MutT_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a mut T; 2], u64) { (mk_arr_MutT(s), mk_u64(s)) }
fn mk_arr_MutT<'a, T>(s: &mut Src<'a, T>) -> [&'a mut T; 2] { [mk_MutT(s), mk_MutT(s)] }
fn mk_opt_res_MutT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a mut T, String>> { if s.some() { Some(mk_res_MutT_String(s)) } else { None } }
fn mk_res_MutT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a mut T, String> { if s.some() { Ok(mk_MutT(s)) } else { Err(mk_String(s)) } }
fn mk_pair_arr_MutObj_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a mut Obj; 2], u64) { (mk_arr_MutObj(s), mk_u64(s)) }
fn mk_arr_MutObj<'a, T>(s: &mut Src<'a, T>) -> [&'a mut Obj; 2] { [mk_MutObj(s), mk_MutObj(s)] }
fn mk_opt_res_MutObj_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a mut Obj, String>> { if s.some() { Some(mk_res_MutObj_String(s)) } else { None } }
fn mk_res_MutObj_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a mut Obj, String> { if s.some() { Ok(mk_MutObj(s)) } else { Err(mk_String(s)) } }
fn mk_pair_arr_MutsT_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a mut [T]; 2], u64) { (mk_arr_MutsT(s), mk_u64(s)) }
fn mk_arr_MutsT<'a, T>(s: &mut Src<'a, T>) -> [&'a mut [T]; 2] { [mk_MutsT(s), mk_MutsT(s)] }
fn mk_opt_res_MutsT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a mut [T], String>> { if s.some() { Some(mk_res_MutsT_String(s)) } else { None } }
fn mk_res_MutsT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a mut [T], String> { if s.some() { Ok(mk_MutsT(s)) } else { Err(mk_String(s)) } }
fn mk_pair_arr_MutsU64_u64<'a, T>(s: &mut Src<'a, T>) -> ([&'a mut [u64]; 2], u64) { (mk_arr_MutsU64(s), mk_u64(s)) }
fn mk_arr_MutsU64<'a, T>(s: &mut Src<'a, T>) -> [&'a mut [u64]; 2] { [mk_MutsU64(s), mk_MutsU64(s)] }
fn mk_opt_res_MutsU64_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a mut [u64], String>> { if s.some() { Some(mk_res_MutsU64_String(s)) } else { None } }
fn mk_res_MutsU64_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a mut [u64], String> { if s.some() { Ok(mk_MutsU64(s)) } else { Err(mk_String(s)) } }

#[blood::visible]
pub fn change_String(x: &mut String, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_String(s)); let mut o = Out::<()>::new(); sh_String(old, &mut o); o.text }

#[blood::visible]
pub fn change_VecU64(x: &mut Vec<u64>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_VecU64(s)); let mut o = Out::<()>::new(); sh_VecU64(old, &mut o); o.text }

#[blood::visible]
pub fn change_Copied(x: &mut Copied, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_Copied(s)); let mut o = Out::<()>::new(); sh_Copied(old, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_T<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(&mut T) -> String) -> (String, String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let mut x = mk_T(s); let said = f(&mut x); let mut o = Out::new(); sh_T(x, &mut o); (said, o.text, o.values) }

#[blood::visible]
pub fn param_str(x: &str, call: u64) -> String { assert_eq!(call, 4242); let mut o = Out::<()>::new(); sh_str(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_str(x: &str, held: u64) -> String { assert_eq!(held, 4242); turn().await; let mut o = Out::<()>::new(); sh_str(x, &mut o); o.text }

#[blood::visible]
pub fn param_SliceU64(x: &[u64], item: u64) -> String { assert_eq!(item, 4242); let mut o = Out::<()>::new(); sh_SliceU64(x, &mut o); o.text }

#[blood::visible]
pub fn param_RefT<T: Clone>(x: &T, sent: u64) -> (String, Vec<T>) { assert_eq!(sent, 4242); let mut o = Out::new(); sh_RefT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_VecString_String(x: Result<(u64, Vec<String>), String>, parts: u64) -> String { assert_eq!(parts, 4242); let mut o = Out::<()>::new(); sh_res_pair_u64_VecString_String(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Obj_u64_String(seed: u64, pattern: u64) -> Result<Result<(Obj, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Obj_u64_String(s)) }

#[blood::visible]
pub async fn awaited_pair_opt_str_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Option<&'a str>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_str_u64(s) }

#[blood::visible]
pub fn both_pair_u64_opt_bool(seed: u64, pattern: u64, f: impl Fn((u64, Option<bool>)) -> (u64, Option<bool>)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_opt_bool(s)); let mut o = Out::<()>::new(); sh_pair_u64_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_opt_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Option<(bool, u64)>) -> Option<(bool, u64)> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_arr_pair_u64_bool(seed: u64, pattern: u64, mut f: impl FnMut(&mut [(u64, bool); 2]) -> [(u64, bool); 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_pair_u64_bool(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_pair_u64_bool(x, &mut o); sh_arr_pair_u64_bool(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_arr_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut ([bool; 2], u64)) -> ([bool; 2], u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_arr_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); sh_pair_arr_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_bool_String_u64(seed: u64, pattern: u64) -> (Result<bool, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_bool_String_u64(s) }

#[blood::visible]
pub async fn started_pair_u64_res_char_String(seed: u64, pattern: u64) -> (u64, Result<char, String>) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_u64_res_char_String(s) }

#[blood::visible]
pub fn change_arr_opt_u64(x: &mut [Option<u64>; 2], seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_arr_opt_u64(s)); let mut o = Out::<()>::new(); sh_arr_opt_u64(old, &mut o); o.text }

#[blood::visible]
pub fn error_opt_arr_u64(seed: u64, pattern: u64) -> Result<u64, Option<[u64; 2]>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_opt_arr_u64(s)) }

#[blood::visible]
pub fn arg_res_vec_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<Vec<u64>, String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_vec_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_box_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<Box<u64>, String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_box_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_bnd_u64_String(mut f: impl FnMut() -> Result<std::ops::Bound<u64>, String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_vec_res_u64_String(f: impl Fn() -> Result<Vec<Result<u64, String>>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_vec_res_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_pair_u64_arr_bool(mut f: impl FnMut() -> Result<u64, (u64, [bool; 2])>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_u64_arr_bool(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_char_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<(char, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_char_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_u64_char_String(f: Box<dyn FnOnce() -> Result<(u64, char), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_u64_char_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_f64_u64_String(x: Result<(f64, u64), String>, inner: u64) -> String { assert_eq!(inner, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_u64_f64_String(x: Result<(u64, f64), String>, out: u64) -> String { assert_eq!(out, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_u64_f64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_unit_u64_String = std::collections::VecDeque<Result<((), u64), String>>;

#[blood::visible]
pub fn error_res_pair_u64_unit_String(seed: u64, pattern: u64) -> Result<u64, Result<(u64, ()), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_u64_unit_String(s)) }

#[blood::visible]
pub fn arg_pair_arr_Copied_u64(seed: u64, pattern: u64, f: impl FnOnce(([Copied; 2], u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_arr_Copied_u64(s)) }

#[blood::visible]
pub fn arg_opt_opt_MutT<T>(seed: u64, pattern: u64, shelf: &mut Shelf<T>, mut f: impl FnMut(Option<Option<&mut T>>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; f(mk_opt_opt_MutT(s)) }

#[blood::visible]
pub fn both_res_PathCow_String(seed: u64, pattern: u64, f: impl FnOnce(Result<std::borrow::Cow<'static, std::path::Path>, String>) -> Result<std::borrow::Cow<'static, std::path::Path>, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_PathCow_String(s)); let mut o = Out::<()>::new(); sh_res_PathCow_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_arr_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<[u64; 2], String>) -> Result<[u64; 2], String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_arr_u64_String(s)); let mut o = Out::<()>::new(); sh_res_arr_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_box_res_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Box<Result<u64, String>>) -> Box<Result<u64, String>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_box_res_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_box_res_u64_String(x, &mut o); sh_box_res_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_bnd_res_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut std::ops::Bound<Result<u64, String>>) -> std::ops::Bound<Result<u64, String>> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_bnd_res_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_bnd_res_u64_String(x, &mut o); sh_bnd_res_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_pair_opt_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut (Option<bool>, u64)) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_opt_bool_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_pair_opt_bool_u64(f: impl FnOnce() -> (Option<bool>, u64)) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_pair_opt_bool_u64(f: impl Fn() -> Result<(Option<bool>, u64), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn param_arr_opt_bool(x: [Option<bool>; 2], part0_0: u64) -> String { assert_eq!(part0_0, 4242); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_arr_opt_bool(seed: u64, pattern: u64) -> Result<[Option<bool>; 2], String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_arr_opt_bool(s)) }

#[blood::visible]
pub fn kept_arg_arr_opt_bool(seed: u64, pattern: u64, f: Box<dyn FnOnce([Option<bool>; 2]) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_opt_bool(s)) }

#[blood::visible]
pub fn kept_answer_arr_opt_bool(f: Box<dyn Fn() -> [Option<bool>; 2] + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_arr_opt_bool(x: [Option<bool>; 2], slot: u64) -> String { assert_eq!(slot, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_arr_opt_bool(x: [Option<bool>; 2], some: u64) -> String { assert_eq!(some, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub async fn started_arr_opt_bool(seed: u64, pattern: u64) -> [Option<bool>; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_opt_bool(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_arr_opt_bool = std::collections::VecDeque<[Option<bool>; 2]>;

#[blood::visible]
pub fn change_pair_u64_pair_bool_u64(x: &mut (u64, (bool, u64)), seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_pair_u64_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(old, &mut o); o.text }

#[blood::visible]
pub async fn awaited_arr_arr_bool(seed: u64, pattern: u64) -> [[bool; 2]; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_arr_bool(s) }

#[blood::visible]
pub fn both_pair_arr_char_u64(seed: u64, pattern: u64, f: impl Fn(([char; 2], u64)) -> ([char; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_char_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_char_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_vec_char_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((Vec<char>, u64)) -> (Vec<char>, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_char_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_char_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_f64_u64(seed: u64, pattern: u64, f: impl Fn((Box<f64>, u64)) -> (Box<f64>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_f64_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_bnd_f64_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((std::ops::Bound<f64>, u64)) -> (std::ops::Bound<f64>, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_f64_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_f64_String_u64(seed: u64, pattern: u64) -> (Result<f64, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_f64_String_u64(s) }

#[blood::visible]
pub fn answer_err_res_pair_Ordering_u64_String(f: impl Fn() -> Result<u64, Result<(std::cmp::Ordering, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_arr_Tag_u64<T>(seed: u64, pattern: u64) -> ([Tag<T>; 2], u64) { let s = &mut Src::new(seed, pattern); mk_pair_arr_Tag_u64(s) }

#[blood::visible]
pub fn result_pair_opt_PathCow_u64(seed: u64, pattern: u64) -> (Option<std::borrow::Cow<'static, std::path::Path>>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_PathCow_u64(s) }

#[blood::visible]
pub async fn started_pair_pair_u64_str_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> ((u64, &'a str), u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_pair_u64_str_u64(s) }

#[blood::visible]
pub fn change_vec_T<T>(x: &mut Vec<T>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_vec_T(s)); let mut o = Out::new(); sh_vec_T(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_bnd_vec_u64(seed: u64, pattern: u64, f: impl Fn(std::ops::Bound<Vec<u64>>) -> std::ops::Bound<Vec<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_bnd_vec_u64(s)); let mut o = Out::<()>::new(); sh_bnd_vec_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_u64_box_bool(seed: u64, pattern: u64, mut f: Box<dyn FnMut((u64, Box<bool>)) -> (u64, Box<bool>) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_box_bool(s)); let mut o = Out::<()>::new(); sh_pair_u64_box_bool(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_opt_unit_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((Option<()>, u64)) -> (Option<()>, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_unit_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_u64_Ordering_String(x: &mut Result<(u64, std::cmp::Ordering), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_u64_Ordering_String(s)); let mut o = Out::<()>::new(); sh_res_pair_u64_Ordering_String(old, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_arr_Ordering_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(([std::cmp::Ordering; 2], u64)) -> ([std::cmp::Ordering; 2], u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Ordering_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn error_pair_arr_Obj_u64(seed: u64, pattern: u64) -> Result<u64, ([Obj; 2], u64)> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_pair_arr_Obj_u64(s)) }

#[blood::visible]
pub fn param_pair_arr_PathCow_u64(x: ([std::borrow::Cow<'static, std::path::Path>; 2], u64), said: u64) -> String { assert_eq!(said, 4242); let mut o = Out::<()>::new(); sh_pair_arr_PathCow_u64(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_pair_vec_PathCow_u64(seed: u64, pattern: u64) -> Result<(Vec<std::borrow::Cow<'static, std::path::Path>>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_vec_PathCow_u64(s)) }

#[blood::visible]
pub fn error_pair_box_PathCow_u64(seed: u64, pattern: u64) -> Result<u64, (Box<std::borrow::Cow<'static, std::path::Path>>, u64)> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_pair_box_PathCow_u64(s)) }

#[blood::visible]
pub fn arg_pair_bnd_PathCow_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::borrow::Cow<'static, std::path::Path>>, u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_bnd_PathCow_u64(s)) }

#[blood::visible]
pub fn fallible_pair_arr_Shelf_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<([Shelf<T>; 2], u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_pair_arr_Shelf_u64(s)) }

#[blood::visible]
pub fn fallible_pair_opt_Steps_u64(seed: u64, pattern: u64) -> Result<(Option<impl Iterator<Item = u64>>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_opt_Steps_u64(s)) }

#[blood::visible]
pub fn result_opt_pair_Steps_u64(seed: u64, pattern: u64) -> Option<(impl Iterator<Item = u64>, u64)> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_pair_Steps_u64(s) }

#[blood::visible]
pub fn error_opt_pair_str_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<u64, Option<(&'a str, u64)>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_opt_pair_str_u64(s)) }

#[blood::visible]
pub fn result_pair_vec_str_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Vec<&'a str>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_vec_str_u64(s) }

#[blood::visible]
pub fn error_pair_opt_SliceU64_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<u64, (Option<&'a [u64]>, u64)> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_pair_opt_SliceU64_u64(s)) }

#[blood::visible]
pub fn arg_opt_pair_SliceU64_u64(seed: u64, pattern: u64, f: impl Fn(Option<(&[u64], u64)>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_pair_SliceU64_u64(s)) }

#[blood::visible]
pub fn kept_arg_opt_pair_u64_SliceU64(seed: u64, pattern: u64, f: Box<dyn Fn(Option<(u64, &[u64])>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_pair_u64_SliceU64(s)) }

#[blood::visible]
pub fn result_opt_res_SliceU64_String<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Option<Result<&'a [u64], String>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_SliceU64_String(s) }

#[blood::visible]
pub fn arg_pair_opt_Spans_u64(seed: u64, pattern: u64, f: impl Fn((Option<&[std::ops::Range<u64>]>, u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_opt_Spans_u64(s)) }

#[blood::visible]
pub fn error_pair_u64_pair_Spans_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<u64, (u64, (&'a [std::ops::Range<u64>], u64))> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_pair_u64_pair_Spans_u64(s)) }

#[blood::visible]
pub fn kept_arg_pair_opt_RefT_u64<T: Send + 'static>(seed: u64, pattern: u64, shelf: &Shelf<T>, f: Box<dyn FnOnce((Option<&T>, u64)) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_pair_opt_RefT_u64(s)) }

#[blood::visible]
pub async fn awaited_opt_pair_RefT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<(&'a T, u64)> { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_pair_RefT_u64(s) }

#[blood::visible]
pub async fn started_opt_pair_u64_RefT<'a, T: Send + 'static + 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<(u64, &'a T)> { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_pair_u64_RefT(s) }

#[blood::visible]
pub async fn started_pair_opt_SliceT_u64<'a, T: Send + 'static + 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> (Option<&'a [T]>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_opt_SliceT_u64(s) }

#[blood::visible]
pub fn arg_pair_u64_pair_SliceT_u64<T>(seed: u64, pattern: u64, shelf: &Shelf<T>, f: impl FnOnce((u64, (&[T], u64))) -> String) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_pair_u64_pair_SliceT_u64(s)) }

#[blood::visible]
pub async fn awaited_pair_pair_u64_SliceT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> ((u64, &'a [T]), u64) { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_pair_u64_SliceT_u64(s) }

#[blood::visible]
pub fn error_arr_pair_Strip_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<u64, [(&'a Row<T>, u64); 2]> { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Err(mk_arr_pair_Strip_u64(s)) }

#[blood::visible]
pub async fn awaited_arr_pair_u64_Strip<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> [(u64, &'a Row<T>); 2] { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_arr_pair_u64_Strip(s) }

#[blood::visible]
pub fn kept_arg_pair_u64_pair_RefObj_u64(seed: u64, pattern: u64, f: Box<dyn FnOnce((u64, (&Obj, u64))) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_u64_pair_RefObj_u64(s)) }

#[blood::visible]
pub async fn started_arr_pair_u64_RefObj<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> [(u64, &'a Obj); 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_pair_u64_RefObj(s) }

#[blood::visible]
pub fn fallible_opt_pair_MutT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Result<Option<(&'a mut T, u64)>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; Ok(mk_opt_pair_MutT_u64(s)) }

#[blood::visible]
pub fn result_pair_pair_u64_MutT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> ((u64, &'a mut T), u64) { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_pair_u64_MutT_u64(s) }

#[blood::visible]
pub fn arg_arr_pair_MutObj_u64(seed: u64, pattern: u64, mut f: impl FnMut([(&mut Obj, u64); 2]) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_pair_MutObj_u64(s)) }

#[blood::visible]
pub fn param_pair_u64_Spans(x: (u64, &[std::ops::Range<u64>]), place: u64) -> String { assert_eq!(place, 4242); let mut o = Out::<()>::new(); sh_pair_u64_Spans(x, &mut o); o.text }

#[blood::visible]
pub fn arg_opt_Strip<T>(seed: u64, pattern: u64, shelf: &Shelf<T>, mut f: impl FnMut(Option<&Row<T>>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_opt_Strip(s)) }

#[blood::visible]
pub fn both_opt_RefObj(seed: u64, pattern: u64, f: impl for<'a> FnOnce(Option<&'a Obj>) -> Option<&'a Obj>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_RefObj(s)); let mut o = Out::<()>::new(); sh_opt_RefObj(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_opt_opt_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<Option<u64>>) -> Option<Option<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_opt_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); sh_opt_opt_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_opt_opt_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Option<Option<u64>>) -> Option<Option<u64>> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_opt_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); sh_opt_opt_u64(y, &mut o); o.text }

#[blood::visible]
pub fn answer_err_opt_opt_u64(mut f: impl FnMut() -> Result<u64, Option<Option<u64>>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_arr_opt_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [Option<u64>; 2]) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_opt_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_arr_opt_u64(f: impl FnOnce() -> [Option<u64>; 2]) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_arr_opt_u64(f: impl Fn() -> Result<[Option<u64>; 2], String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn error_opt_opt_bool(seed: u64, pattern: u64) -> Result<u64, Option<Option<bool>>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_opt_opt_bool(s)) }

#[blood::visible]
pub fn arg_arr_opt_bool(seed: u64, pattern: u64, f: impl Fn([Option<bool>; 2]) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_opt_bool(s)) }

#[blood::visible]
pub async fn awaited_vec_pair_bool_u64(seed: u64, pattern: u64) -> Vec<(bool, u64)> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_vec_pair_bool_u64(s) }

#[blood::visible]
pub fn result_box_pair_bool_u64(seed: u64, pattern: u64) -> Box<(bool, u64)> { let s = &mut Src::<()>::new(seed, pattern); mk_box_pair_bool_u64(s) }

#[blood::visible]
pub fn result_bnd_pair_bool_u64(seed: u64, pattern: u64) -> std::ops::Bound<(bool, u64)> { let s = &mut Src::<()>::new(seed, pattern); mk_bnd_pair_bool_u64(s) }

#[blood::visible]
pub fn both_pair_u64_vec_bool(seed: u64, pattern: u64, f: impl Fn((u64, Vec<bool>)) -> (u64, Vec<bool>)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_vec_bool(s)); let mut o = Out::<()>::new(); sh_pair_u64_vec_bool(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_u64_bnd_bool(seed: u64, pattern: u64, f: impl Fn((u64, std::ops::Bound<bool>)) -> (u64, std::ops::Bound<bool>)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_bnd_bool(s)); let mut o = Out::<()>::new(); sh_pair_u64_bnd_bool(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_arr_unit_u64(seed: u64, pattern: u64, f: impl Fn(([(); 2], u64)) -> ([(); 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_unit_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_unit_String_u64(seed: u64, pattern: u64) -> (Result<(), String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_unit_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Ordering_u64(seed: u64, pattern: u64, f: impl Fn((Option<std::cmp::Ordering>, u64)) -> (Option<std::cmp::Ordering>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Ordering_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Ordering_String_u64(seed: u64, pattern: u64) -> (Result<std::cmp::Ordering, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Ordering_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Duration_u64(seed: u64, pattern: u64, f: impl Fn((Option<std::time::Duration>, u64)) -> (Option<std::time::Duration>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Duration_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Duration_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<(std::time::Duration, u64), String>) -> Result<(std::time::Duration, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Duration_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Duration_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::time::Duration), String>) -> Result<(u64, std::time::Duration), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Duration_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Duration_String(x, &mut o); sh_res_pair_u64_Duration_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Duration_String_u64(seed: u64, pattern: u64) -> (Result<std::time::Duration, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Duration_String_u64(s) }

#[blood::visible]
pub fn both_opt_pair_String_u64(seed: u64, pattern: u64, f: impl Fn(Option<(String, u64)>) -> Option<(String, u64)>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_pair_String_u64(s)); let mut o = Out::<()>::new(); sh_opt_pair_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_opt_VecU64_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Vec<u64>>, u64)) -> (Option<Vec<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_VecU64_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Vec<u64>, u64), String>) -> Result<(Vec<u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_VecU64_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_VecU64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, Vec<u64>), String>) -> Result<(u64, Vec<u64>), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_VecU64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_VecU64_String(x, &mut o); sh_res_pair_u64_VecU64_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_VecU64_String_u64(seed: u64, pattern: u64) -> (Result<Vec<u64>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_VecU64_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_VecString_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Vec<String>>, u64)) -> (Option<Vec<String>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_VecString_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_VecString_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Vec<String>, u64), String>) -> Result<(Vec<String>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_VecString_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_VecString_String_u64(seed: u64, pattern: u64) -> (Result<Vec<String>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_VecString_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_ArcNums_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::sync::Arc<Vec<u64>>>, u64)) -> (Option<std::sync::Arc<Vec<u64>>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_ArcNums_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_ArcNums_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_ArcNums_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::sync::Arc<Vec<u64>>, u64), String>) -> Result<(std::sync::Arc<Vec<u64>>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_ArcNums_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_ArcNums_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::sync::Arc<Vec<u64>>), String>) -> Result<(u64, std::sync::Arc<Vec<u64>>), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_ArcNums_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_ArcNums_String(x, &mut o); sh_res_pair_u64_ArcNums_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_ArcNums_String_u64(seed: u64, pattern: u64) -> (Result<std::sync::Arc<Vec<u64>>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_ArcNums_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Keyed_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> (Option<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Keyed_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Keyed_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Keyed_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>) -> Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Keyed_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Keyed_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::collections::BTreeMap<[u8; 2], u64>), String>) -> Result<(u64, std::collections::BTreeMap<[u8; 2], u64>), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Keyed_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Keyed_String(x, &mut o); sh_res_pair_u64_Keyed_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Keyed_String_u64(seed: u64, pattern: u64) -> (Result<std::collections::BTreeMap<[u8; 2], u64>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Keyed_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Plain_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Plain>, u64)) -> (Option<Plain>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Plain_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Plain_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Plain, u64), String>) -> Result<(Plain, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Plain_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Plain_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, Plain), String>) -> Result<(u64, Plain), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Plain_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Plain_String(x, &mut o); sh_res_pair_u64_Plain_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Plain_String_u64(seed: u64, pattern: u64) -> (Result<Plain, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Plain_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Owned_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Owned>, u64)) -> (Option<Owned>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Owned_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Owned_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Owned, u64), String>) -> Result<(Owned, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Owned_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Owned_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, Owned), String>) -> Result<(u64, Owned), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Owned_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Owned_String(x, &mut o); sh_res_pair_u64_Owned_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Owned_String_u64(seed: u64, pattern: u64) -> (Result<Owned, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Owned_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Enum_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Enum>, u64)) -> (Option<Enum>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Enum_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Enum_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Enum, u64), String>) -> Result<(Enum, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Enum_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Enum_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, Enum), String>) -> Result<(u64, Enum), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Enum_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Enum_String(x, &mut o); sh_res_pair_u64_Enum_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Enum_String_u64(seed: u64, pattern: u64) -> (Result<Enum, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Enum_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Copied_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Copied>, u64)) -> (Option<Copied>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Copied_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Copied_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Copied_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Copied, u64), String>) -> Result<(Copied, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Copied_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_u64_Copied_String(x: Result<(u64, Copied), String>, text: u64) -> String { assert_eq!(text, 4242); let mut o = Out::<()>::new(); sh_res_pair_u64_Copied_String(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Copied_String_u64(seed: u64, pattern: u64) -> (Result<Copied, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Copied_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Tag_u64<T>(seed: u64, pattern: u64, f: impl FnOnce((Option<Tag<T>>, u64)) -> (Option<Tag<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let x = f(mk_pair_opt_Tag_u64(s)); let mut o = Out::new(); sh_pair_opt_Tag_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_res_pair_Tag_u64_String<T: Send + 'static>(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Tag<T>, u64), String>) -> Result<(Tag<T>, u64), String> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let x = f(mk_res_pair_Tag_u64_String(s)); let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_Tag_String<T>(x: Result<(u64, Tag<T>), String>, held: u64) -> (String, Vec<T>) { assert_eq!(held, 4242); let mut o = Out::new(); sh_res_pair_u64_Tag_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_res_Tag_String_u64<T>(seed: u64, pattern: u64) -> (Result<Tag<T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); mk_pair_res_Tag_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Obj_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<Obj>, u64)) -> (Option<Obj>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Obj_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Obj_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_u64_Obj_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(u64, Obj), String>) -> Result<(u64, Obj), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_u64_Obj_String(s)); let mut o = Out::<()>::new(); sh_res_pair_u64_Obj_String(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Obj_String_u64(seed: u64, pattern: u64) -> (Result<Obj, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Obj_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_NonZero_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::num::NonZero<u32>>, u64)) -> (Option<std::num::NonZero<u32>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_NonZero_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_NonZero_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_NonZero_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::num::NonZero<u32>, u64), String>) -> Result<(std::num::NonZero<u32>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_NonZero_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_NonZero_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::num::NonZero<u32>), String>) -> Result<(u64, std::num::NonZero<u32>), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_NonZero_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_NonZero_String(x, &mut o); sh_res_pair_u64_NonZero_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_NonZero_String_u64(seed: u64, pattern: u64) -> (Result<std::num::NonZero<u32>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_NonZero_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Range_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::ops::Range<u64>>, u64)) -> (Option<std::ops::Range<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Range_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Range_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Range_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::ops::Range<u64>, u64), String>) -> Result<(std::ops::Range<u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Range_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Range_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::ops::Range<u64>), String>) -> Result<(u64, std::ops::Range<u64>), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Range_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Range_String(x, &mut o); sh_res_pair_u64_Range_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Range_String_u64(seed: u64, pattern: u64) -> (Result<std::ops::Range<u64>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Range_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_U128_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<u128>, u64)) -> (Option<u128>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_U128_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_U128_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_U128_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(u128, u64), String>) -> Result<(u128, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_U128_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_U128_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, u128), String>) -> Result<(u64, u128), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_U128_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_U128_String(x, &mut o); sh_res_pair_u64_U128_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_U128_String_u64(seed: u64, pattern: u64) -> (Result<u128, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_U128_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Ip_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::net::IpAddr>, u64)) -> (Option<std::net::IpAddr>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Ip_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Ip_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Ip_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::net::IpAddr, u64), String>) -> Result<(std::net::IpAddr, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Ip_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Ip_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::net::IpAddr), String>) -> Result<(u64, std::net::IpAddr), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Ip_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Ip_String(x, &mut o); sh_res_pair_u64_Ip_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Ip_String_u64(seed: u64, pattern: u64) -> (Result<std::net::IpAddr, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Ip_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Whole_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::ops::RangeInclusive<u64>>, u64)) -> (Option<std::ops::RangeInclusive<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_Whole_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_Whole_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_Whole_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::ops::RangeInclusive<u64>, u64), String>) -> Result<(std::ops::RangeInclusive<u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_Whole_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_Whole_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::ops::RangeInclusive<u64>), String>) -> Result<(u64, std::ops::RangeInclusive<u64>), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_Whole_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_Whole_String(x, &mut o); sh_res_pair_u64_Whole_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_Whole_String_u64(seed: u64, pattern: u64) -> (Result<std::ops::RangeInclusive<u64>, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Whole_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_OsPath_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<std::path::PathBuf>, u64)) -> (Option<std::path::PathBuf>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_OsPath_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_OsPath_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_pair_OsPath_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::path::PathBuf, u64), String>) -> Result<(std::path::PathBuf, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_pair_OsPath_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_u64_OsPath_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u64, std::path::PathBuf), String>) -> Result<(u64, std::path::PathBuf), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_u64_OsPath_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_u64_OsPath_String(x, &mut o); sh_res_pair_u64_OsPath_String(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_OsPath_String_u64(seed: u64, pattern: u64) -> (Result<std::path::PathBuf, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_OsPath_String_u64(s) }

#[blood::visible]
pub fn arg_changed_res_pair_PathCow_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::borrow::Cow<'static, std::path::Path>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_PathCow_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_PathCow_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub async fn param_awaited_res_pair_u64_PathCow_String(x: Result<(u64, std::borrow::Cow<'static, std::path::Path>), String>, boxed: u64) -> String { assert_eq!(boxed, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_u64_PathCow_String(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_opt_T_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Option<T>, u64)) -> (Option<T>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_opt_T_u64(s)); let mut o = Out::new(); sh_pair_opt_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_res_pair_T_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(T, u64), String>) -> Result<(T, u64), String> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_res_pair_T_u64_String(s)); let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_T_String<T>(x: Result<(u64, T), String>, inner: u64) -> (String, Vec<T>) { assert_eq!(inner, 4242); let mut o = Out::new(); sh_res_pair_u64_T_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn result_pair_res_T_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<T, String>, u64) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_T_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_VecT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Option<Vec<T>>, u64)) -> (Option<Vec<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_opt_VecT_u64(s)); let mut o = Out::new(); sh_pair_opt_VecT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_res_pair_VecT_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(Vec<T>, u64), String>) -> Result<(Vec<T>, u64), String> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_res_pair_VecT_u64_String(s)); let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_VecT_String<T>(x: Result<(u64, Vec<T>), String>, sent: u64) -> (String, Vec<T>) { assert_eq!(sent, 4242); let mut o = Out::new(); sh_res_pair_u64_VecT_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn result_pair_res_VecT_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Vec<T>, String>, u64) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_VecT_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_MapT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Option<std::collections::BTreeMap<u64, T>>, u64)) -> (Option<std::collections::BTreeMap<u64, T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_opt_MapT_u64(s)); let mut o = Out::new(); sh_pair_opt_MapT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_res_pair_MapT_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(std::collections::BTreeMap<u64, T>, u64), String>) -> Result<(std::collections::BTreeMap<u64, T>, u64), String> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_res_pair_MapT_u64_String(s)); let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_MapT_String<T>(x: Result<(u64, std::collections::BTreeMap<u64, T>), String>, a1: u64) -> (String, Vec<T>) { assert_eq!(a1, 4242); let mut o = Out::new(); sh_res_pair_u64_MapT_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn result_pair_res_MapT_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<std::collections::BTreeMap<u64, T>, String>, u64) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_MapT_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Shelf_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Option<Shelf<T>>, u64)) -> (Option<Shelf<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_opt_Shelf_u64(s)); let mut o = Out::new(); sh_pair_opt_Shelf_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_res_pair_Shelf_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(Shelf<T>, u64), String>) -> Result<(Shelf<T>, u64), String> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_res_pair_Shelf_u64_String(s)); let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_Shelf_String<T>(x: Result<(u64, Shelf<T>), String>, number: u64) -> (String, Vec<T>) { assert_eq!(number, 4242); let mut o = Out::new(); sh_res_pair_u64_Shelf_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn result_pair_res_Shelf_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Shelf<T>, String>, u64) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_Shelf_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_Roll_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Option<Box<Row<T>>>, u64)) -> (Option<Box<Row<T>>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_opt_Roll_u64(s)); let mut o = Out::new(); sh_pair_opt_Roll_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_res_pair_Roll_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(Box<Row<T>>, u64), String>) -> Result<(Box<Row<T>>, u64), String> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_res_pair_Roll_u64_String(s)); let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_res_pair_u64_Roll_String<T>(x: Result<(u64, Box<Row<T>>), String>, taken: u64) -> (String, Vec<T>) { assert_eq!(taken, 4242); let mut o = Out::new(); sh_res_pair_u64_Roll_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn result_pair_arr_Roll_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> ([Box<Row<T>>; 2], u64) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_arr_Roll_u64(s) }

#[blood::visible]
pub async fn awaited_pair_res_Roll_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Box<Row<T>>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_Roll_String_u64(s) }

#[blood::visible]
pub async fn awaited_pair_res_Steps_String_u64(seed: u64, pattern: u64) -> (Result<impl Iterator<Item = u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Steps_String_u64(s) }

#[blood::visible]
pub fn result_pair_opt_Call_u64(seed: u64, pattern: u64) -> (Option<impl Fn(u64) -> u64>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_Call_u64(s) }

#[blood::visible]
pub fn fallible_res_pair_Call_u64_String(seed: u64, pattern: u64) -> Result<Result<(impl Fn(u64) -> u64, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Call_u64_String(s)) }

#[blood::visible]
pub async fn awaited_pair_res_Call_String_u64(seed: u64, pattern: u64) -> (Result<impl Fn(u64) -> u64, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Call_String_u64(s) }

#[blood::visible]
pub fn kept_arg_arr_pair_str_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut([(&str, u64); 2]) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_pair_str_u64(s)) }

#[blood::visible]
pub fn fallible_pair_arr_str_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<([&'a str; 2], u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_arr_str_u64(s)) }

#[blood::visible]
pub fn fallible_pair_arr_SliceU64_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<([&'a [u64]; 2], u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_arr_SliceU64_u64(s)) }

#[blood::visible]
pub fn result_pair_arr_Spans_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> ([&'a [std::ops::Range<u64>]; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_Spans_u64(s) }

#[blood::visible]
pub fn fallible_pair_vec_Spans_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<(Vec<&'a [std::ops::Range<u64>]>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_vec_Spans_u64(s)) }

#[blood::visible]
pub async fn awaited_pair_res_Spans_String_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Result<&'a [std::ops::Range<u64>], String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Spans_String_u64(s) }

#[blood::visible]
pub fn result_pair_arr_RefT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> ([&'a T; 2], u64) { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_arr_RefT_u64(s) }

#[blood::visible]
pub fn fallible_pair_vec_RefT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<(Vec<&'a T>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Ok(mk_pair_vec_RefT_u64(s)) }

#[blood::visible]
pub fn result_pair_arr_SliceT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> ([&'a [T]; 2], u64) { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_arr_SliceT_u64(s) }

#[blood::visible]
pub fn fallible_pair_vec_SliceT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<(Vec<&'a [T]>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Ok(mk_pair_vec_SliceT_u64(s)) }

#[blood::visible]
pub fn result_pair_arr_Strip_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> ([&'a Row<T>; 2], u64) { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_arr_Strip_u64(s) }

#[blood::visible]
pub fn result_pair_arr_RefObj_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> ([&'a Obj; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_RefObj_u64(s) }

#[blood::visible]
pub fn kept_arg_opt_opt_MutT<T: Send + 'static>(seed: u64, pattern: u64, shelf: &mut Shelf<T>, f: Box<dyn FnOnce(Option<Option<&mut T>>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; f(mk_opt_opt_MutT(s)) }

#[blood::visible]
pub fn result_pair_opt_MutObj_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> (Option<&'a mut Obj>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_MutObj_u64(s) }

#[blood::visible]
pub fn fallible_opt_pair_u64_MutObj<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Result<Option<(u64, &'a mut Obj)>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_opt_pair_u64_MutObj(s)) }

#[blood::visible]
pub fn result_pair_opt_MutsT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> (Option<&'a mut [T]>, u64) { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_opt_MutsT_u64(s) }

#[blood::visible]
pub fn fallible_opt_pair_MutsT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Result<Option<(&'a mut [T], u64)>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; Ok(mk_opt_pair_MutsT_u64(s)) }

#[blood::visible]
pub fn error_opt_pair_u64_MutsT<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Result<u64, Option<(u64, &'a mut [T])>> { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; Err(mk_opt_pair_u64_MutsT(s)) }

#[blood::visible]
pub fn result_pair_opt_MutsU64_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> (Option<&'a mut [u64]>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_MutsU64_u64(s) }

#[blood::visible]
pub fn fallible_opt_pair_MutsU64_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Result<Option<(&'a mut [u64], u64)>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_opt_pair_MutsU64_u64(s)) }

#[blood::visible]
pub fn error_opt_pair_u64_MutsU64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Result<u64, Option<(u64, &'a mut [u64])>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_opt_pair_u64_MutsU64(s)) }

#[blood::visible]
pub fn changed_both_Copied(seed: u64, pattern: u64, mut f: impl FnMut(&mut Copied) -> Copied) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_Copied(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_Copied(x, &mut o); sh_Copied(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_Copied(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Copied) -> Copied + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_Copied(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_Copied(x, &mut o); sh_Copied(y, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_Copied(seed: u64, pattern: u64, mut f: impl FnMut(&mut Copied) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_Copied(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_Copied(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn changed_both_Tag<T>(seed: u64, pattern: u64, mut f: impl FnMut(&mut Tag<T>) -> Tag<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let mut x = mk_Tag(s); let y = f(&mut x); let mut o = Out::new(); sh_Tag(x, &mut o); sh_Tag(y, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_changed_Tag<T: Send + 'static>(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Tag<T>) -> Tag<T> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let mut x = mk_Tag(s); let y = f(&mut x); let mut o = Out::new(); sh_Tag(x, &mut o); sh_Tag(y, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn arg_changed_Tag<T>(seed: u64, pattern: u64, mut f: impl FnMut(&mut Tag<T>) -> String) -> (String, String, Vec<T>) { let s = &mut Src::new(seed, pattern); let mut x = mk_Tag(s); let said = f(&mut x); let mut o = Out::new(); sh_Tag(x, &mut o); (said, o.text, o.values) }

#[blood::visible]
pub fn change_Obj(x: &mut Obj, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_Obj(s)); let mut o = Out::<()>::new(); sh_Obj(old, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_PathCow(mut f: impl FnMut() -> Result<std::borrow::Cow<'static, std::path::Path>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_PathCow(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_PathCow(f: impl FnOnce() -> Result<u64, std::borrow::Cow<'static, std::path::Path>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_PathCow(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_T<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(&mut T) -> T) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let mut x = mk_T(s); let y = f(&mut x); let mut o = Out::new(); sh_T(x, &mut o); sh_T(y, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_changed_T<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, mut f: Box<dyn FnMut(&mut T) -> T + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let mut x = mk_T(s); let y = f(&mut x); let mut o = Out::new(); sh_T(x, &mut o); sh_T(y, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn change_VecT<T>(x: &mut Vec<T>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_VecT(s)); let mut o = Out::new(); sh_VecT(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn change_Shelf<T>(x: &mut Shelf<T>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_Shelf(s)); let mut o = Out::new(); sh_Shelf(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn change_Roll<T>(x: &mut Box<Row<T>>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_Roll(s)); let mut o = Out::new(); sh_Roll(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_str(seed: u64, pattern: u64, f: impl for<'a> Fn(&'a str) -> &'a str) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_str(s)); let mut o = Out::<()>::new(); sh_str(x, &mut o); o.text }

#[blood::visible]
pub fn both_SliceU64(seed: u64, pattern: u64, f: impl for<'a> Fn(&'a [u64]) -> &'a [u64]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_SliceU64(s)); let mut o = Out::<()>::new(); sh_SliceU64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_Strip<T: Send + 'static>(seed: u64, pattern: u64, shelf: &Shelf<T>, mut f: Box<dyn FnMut(&Row<T>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_Strip(s)) }

#[blood::visible]
pub fn arg_MutsT<T>(seed: u64, pattern: u64, shelf: &mut Shelf<T>, f: impl FnOnce(&mut [T]) -> String) -> String { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; f(mk_MutsT(s)) }

#[blood::visible]
pub fn kept_arg_MutsT<T: Send + 'static>(seed: u64, pattern: u64, shelf: &mut Shelf<T>, f: Box<dyn Fn(&mut [T]) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; f(mk_MutsT(s)) }

#[blood::visible]
pub fn arg_MutsU64(seed: u64, pattern: u64, f: impl Fn(&mut [u64]) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_MutsU64(s)) }

#[blood::visible]
pub fn kept_arg_MutsU64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [u64]) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_MutsU64(s)) }

#[blood::visible]
pub fn changed_both_res_PathCow_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<std::borrow::Cow<'static, std::path::Path>, String>) -> Result<std::borrow::Cow<'static, std::path::Path>, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_PathCow_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_PathCow_String(x, &mut o); sh_res_PathCow_String(y, &mut o); o.text }

#[blood::visible]
pub fn answer_res_PathCow_String(f: impl Fn() -> Result<std::borrow::Cow<'static, std::path::Path>, String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_PathCow_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_res_PathCow_String(mut f: Box<dyn FnMut() -> Result<std::borrow::Cow<'static, std::path::Path>, String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_PathCow_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_SliceU64_u64(x: (&[u64], u64), inner: u64) -> String { assert_eq!(inner, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_SliceU64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_Spans_u64(x: (&[std::ops::Range<u64>], u64), out: u64) -> String { assert_eq!(out, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_Spans_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_RefT_u64<T: Clone>(x: (&T, u64), run: u64) -> (String, Vec<T>) { assert_eq!(run, 4242); turn().await; let mut o = Out::new(); sh_pair_RefT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_pair_SliceT_u64<T: Clone>(x: (&[T], u64), said: u64) -> (String, Vec<T>) { assert_eq!(said, 4242); let mut o = Out::new(); sh_pair_SliceT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_pair_SliceT_u64<T: Clone>(x: (&[T], u64), some: u64) -> (String, Vec<T>) { assert_eq!(some, 4242); turn().await; let mut o = Out::new(); sh_pair_SliceT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_pair_Strip_u64<T: Clone>(x: (&Row<T>, u64), state: u64) -> (String, Vec<T>) { assert_eq!(state, 4242); let mut o = Out::new(); sh_pair_Strip_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_pair_Strip_u64<T: Clone>(x: (&Row<T>, u64), token: u64) -> (String, Vec<T>) { assert_eq!(token, 4242); turn().await; let mut o = Out::new(); sh_pair_Strip_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_pair_RefObj_u64(x: (&Obj, u64), word0_0: u64) -> String { assert_eq!(word0_0, 4242); let mut o = Out::<()>::new(); sh_pair_RefObj_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_RefObj_u64(x: (&Obj, u64), answer: u64) -> String { assert_eq!(answer, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_RefObj_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_opt_opt_u64(seed: u64, pattern: u64, f: impl Fn(Option<Option<u64>>) -> Option<Option<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_opt_u64(s)); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_opt_opt_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Option<Option<u64>>) -> Option<Option<u64>> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_opt_u64(s)); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn param_opt_opt_u64(x: Option<Option<u64>>, all: u64) -> String { assert_eq!(all, 4242); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_opt_opt_u64(x: &mut Option<Option<u64>>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_opt_opt_u64(s)); let mut o = Out::<()>::new(); sh_opt_opt_u64(old, &mut o); o.text }

#[blood::visible]
pub fn result_opt_opt_u64(seed: u64, pattern: u64) -> Option<Option<u64>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_opt_u64(s) }

#[blood::visible]
pub fn fallible_opt_opt_u64(seed: u64, pattern: u64) -> Result<Option<Option<u64>>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_opt_opt_u64(s)) }

#[blood::visible]
pub fn arg_changed_opt_opt_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<Option<u64>>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_opt_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_opt_opt_u64(f: impl FnOnce() -> Option<Option<u64>>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_opt_opt_u64(f: impl Fn() -> Result<Option<Option<u64>>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_opt_opt_u64(f: Box<dyn Fn() -> Option<Option<u64>> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_opt_opt_u64(x: Option<Option<u64>>, key: u64) -> String { assert_eq!(key, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_opt_opt_u64(x: Option<Option<u64>>, len: u64) -> String { assert_eq!(len, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_opt_opt_u64(seed: u64, pattern: u64) -> Option<Option<u64>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_opt_u64(s) }

#[blood::visible]
pub async fn started_opt_opt_u64(seed: u64, pattern: u64) -> Option<Option<u64>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_opt_u64(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_opt_opt_u64 = std::collections::VecDeque<Option<Option<u64>>>;

#[blood::visible]
pub fn both_arr_opt_u64(seed: u64, pattern: u64, f: impl Fn([Option<u64>; 2]) -> [Option<u64>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_opt_u64(s)); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_arr_opt_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut([Option<u64>; 2]) -> [Option<u64>; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_opt_u64(s)); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_arr_opt_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [Option<u64>; 2]) -> [Option<u64>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_opt_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); sh_arr_opt_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_arr_opt_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [Option<u64>; 2]) -> [Option<u64>; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_opt_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); sh_arr_opt_u64(y, &mut o); o.text }

#[blood::visible]
pub fn result_arr_opt_u64(seed: u64, pattern: u64) -> [Option<u64>; 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_opt_u64(s) }

#[blood::visible]
pub fn error_arr_opt_u64(seed: u64, pattern: u64) -> Result<u64, [Option<u64>; 2]> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_arr_opt_u64(s)) }

#[blood::visible]
pub fn answer_err_arr_opt_u64(mut f: impl FnMut() -> Result<u64, [Option<u64>; 2]>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_arr_opt_u64(seed: u64, pattern: u64) -> [Option<u64>; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_opt_u64(s) }

#[blood::visible]
pub fn both_vec_opt_u64(seed: u64, pattern: u64, f: impl Fn(Vec<Option<u64>>) -> Vec<Option<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_opt_u64(s)); let mut o = Out::<()>::new(); sh_vec_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_box_opt_u64(seed: u64, pattern: u64, f: impl Fn(Box<Option<u64>>) -> Box<Option<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_opt_u64(s)); let mut o = Out::<()>::new(); sh_box_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_bnd_opt_u64(seed: u64, pattern: u64, f: impl Fn(std::ops::Bound<Option<u64>>) -> std::ops::Bound<Option<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_bnd_opt_u64(s)); let mut o = Out::<()>::new(); sh_bnd_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_res_opt_u64_String(seed: u64, pattern: u64, f: impl Fn(Result<Option<u64>, String>) -> Result<Option<u64>, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_opt_u64_String(s)); let mut o = Out::<()>::new(); sh_res_opt_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn both_opt_arr_u64(seed: u64, pattern: u64, f: impl Fn(Option<[u64; 2]>) -> Option<[u64; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_arr_u64(s)); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_opt_arr_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Option<[u64; 2]>) -> Option<[u64; 2]> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_arr_u64(s)); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_opt_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<[u64; 2]>) -> Option<[u64; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_arr_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); sh_opt_arr_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_opt_arr_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Option<[u64; 2]>) -> Option<[u64; 2]> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_arr_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); sh_opt_arr_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_opt_arr_u64(x: Option<[u64; 2]>, number: u64) -> String { assert_eq!(number, 4242); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_opt_arr_u64(x: &mut Option<[u64; 2]>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_opt_arr_u64(s)); let mut o = Out::<()>::new(); sh_opt_arr_u64(old, &mut o); o.text }

#[blood::visible]
pub fn result_opt_arr_u64(seed: u64, pattern: u64) -> Option<[u64; 2]> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_arr_u64(s) }

#[blood::visible]
pub fn fallible_opt_arr_u64(seed: u64, pattern: u64) -> Result<Option<[u64; 2]>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_opt_arr_u64(s)) }

#[blood::visible]
pub fn arg_opt_arr_u64(seed: u64, pattern: u64, f: impl Fn(Option<[u64; 2]>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_arr_u64(s)) }

#[blood::visible]
pub fn arg_changed_opt_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<[u64; 2]>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_arr_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_opt_arr_u64(f: impl FnOnce() -> Option<[u64; 2]>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_opt_arr_u64(f: impl Fn() -> Result<Option<[u64; 2]>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_opt_arr_u64(mut f: impl FnMut() -> Result<u64, Option<[u64; 2]>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_opt_arr_u64(seed: u64, pattern: u64, f: Box<dyn FnOnce(Option<[u64; 2]>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_arr_u64(s)) }

#[blood::visible]
pub fn kept_answer_opt_arr_u64(f: Box<dyn Fn() -> Option<[u64; 2]> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_opt_arr_u64(x: Option<[u64; 2]>, sent: u64) -> String { assert_eq!(sent, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_opt_arr_u64(x: Option<[u64; 2]>, set: u64) -> String { assert_eq!(set, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_opt_arr_u64(seed: u64, pattern: u64) -> Option<[u64; 2]> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_arr_u64(s) }

#[blood::visible]
pub async fn started_opt_arr_u64(seed: u64, pattern: u64) -> Option<[u64; 2]> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_arr_u64(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_opt_arr_u64 = std::collections::VecDeque<Option<[u64; 2]>>;

#[blood::visible]
pub fn both_arr_arr_u64(seed: u64, pattern: u64, f: impl Fn([[u64; 2]; 2]) -> [[u64; 2]; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_arr_u64(s)); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_arr_arr_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut([[u64; 2]; 2]) -> [[u64; 2]; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_arr_u64(s)); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_arr_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [[u64; 2]; 2]) -> [[u64; 2]; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_arr_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); sh_arr_arr_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_arr_arr_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [[u64; 2]; 2]) -> [[u64; 2]; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_arr_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); sh_arr_arr_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_arr_arr_u64(x: [[u64; 2]; 2], said: u64) -> String { assert_eq!(said, 4242); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_arr_arr_u64(x: &mut [[u64; 2]; 2], seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_arr_arr_u64(s)); let mut o = Out::<()>::new(); sh_arr_arr_u64(old, &mut o); o.text }

#[blood::visible]
pub fn result_arr_arr_u64(seed: u64, pattern: u64) -> [[u64; 2]; 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_arr_u64(s) }

#[blood::visible]
pub fn fallible_arr_arr_u64(seed: u64, pattern: u64) -> Result<[[u64; 2]; 2], String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_arr_arr_u64(s)) }

#[blood::visible]
pub fn error_arr_arr_u64(seed: u64, pattern: u64) -> Result<u64, [[u64; 2]; 2]> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_arr_arr_u64(s)) }

#[blood::visible]
pub fn arg_arr_arr_u64(seed: u64, pattern: u64, f: impl Fn([[u64; 2]; 2]) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_arr_u64(s)) }

#[blood::visible]
pub fn arg_changed_arr_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [[u64; 2]; 2]) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_arr_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_arr_arr_u64(f: impl FnOnce() -> [[u64; 2]; 2]) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_arr_arr_u64(f: impl Fn() -> Result<[[u64; 2]; 2], String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_arr_arr_u64(mut f: impl FnMut() -> Result<u64, [[u64; 2]; 2]>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_arr_arr_u64(seed: u64, pattern: u64, f: Box<dyn FnOnce([[u64; 2]; 2]) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_arr_u64(s)) }

#[blood::visible]
pub fn kept_answer_arr_arr_u64(f: Box<dyn Fn() -> [[u64; 2]; 2] + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_arr_arr_u64(x: [[u64; 2]; 2], to: u64) -> String { assert_eq!(to, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_arr_arr_u64(x: [[u64; 2]; 2], token: u64) -> String { assert_eq!(token, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn started_arr_arr_u64(seed: u64, pattern: u64) -> [[u64; 2]; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_arr_u64(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_arr_arr_u64 = std::collections::VecDeque<[[u64; 2]; 2]>;

#[blood::visible]
pub fn both_vec_arr_u64(seed: u64, pattern: u64, f: impl Fn(Vec<[u64; 2]>) -> Vec<[u64; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_arr_u64(s)); let mut o = Out::<()>::new(); sh_vec_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_box_arr_u64(seed: u64, pattern: u64, f: impl Fn(Box<[u64; 2]>) -> Box<[u64; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_arr_u64(s)); let mut o = Out::<()>::new(); sh_box_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_bnd_arr_u64(seed: u64, pattern: u64, f: impl Fn(std::ops::Bound<[u64; 2]>) -> std::ops::Bound<[u64; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_bnd_arr_u64(s)); let mut o = Out::<()>::new(); sh_bnd_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_opt_vec_u64(seed: u64, pattern: u64, f: impl Fn(Option<Vec<u64>>) -> Option<Vec<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_vec_u64(s)); let mut o = Out::<()>::new(); sh_opt_vec_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_arr_vec_u64(seed: u64, pattern: u64, f: impl Fn([Vec<u64>; 2]) -> [Vec<u64>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_vec_u64(s)); let mut o = Out::<()>::new(); sh_arr_vec_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_vec_vec_u64(seed: u64, pattern: u64, f: impl Fn(Vec<Vec<u64>>) -> Vec<Vec<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_vec_u64(s)); let mut o = Out::<()>::new(); sh_vec_vec_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_box_vec_u64(seed: u64, pattern: u64, f: impl Fn(Box<Vec<u64>>) -> Box<Vec<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_vec_u64(s)); let mut o = Out::<()>::new(); sh_box_vec_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_vec_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<Vec<u64>, String>) -> Result<Vec<u64>, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_vec_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); sh_res_vec_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_vec_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<Vec<u64>, String>) -> Result<Vec<u64>, String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_vec_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); sh_res_vec_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_vec_u64_String(x: Result<Vec<u64>, String>, number: u64) -> String { assert_eq!(number, 4242); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn error_res_vec_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<Vec<u64>, String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_vec_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_vec_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<Vec<u64>, String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_vec_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_vec_u64_String(mut f: impl FnMut() -> Result<Vec<u64>, String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_vec_u64_String(f: impl Fn() -> Result<u64, Result<Vec<u64>, String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_vec_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<Vec<u64>, String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_vec_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_vec_u64_String(f: Box<dyn FnOnce() -> Result<Vec<u64>, String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_vec_u64_String(x: Result<Vec<u64>, String>, said: u64) -> String { assert_eq!(said, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_vec_u64_String(x: Result<Vec<u64>, String>, sent: u64) -> String { assert_eq!(sent, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_vec_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_vec_u64_String = std::collections::VecDeque<Result<Vec<u64>, String>>;

#[blood::visible]
pub fn both_opt_box_u64(seed: u64, pattern: u64, f: impl Fn(Option<Box<u64>>) -> Option<Box<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_box_u64(s)); let mut o = Out::<()>::new(); sh_opt_box_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_arr_box_u64(seed: u64, pattern: u64, f: impl Fn([Box<u64>; 2]) -> [Box<u64>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_box_u64(s)); let mut o = Out::<()>::new(); sh_arr_box_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_vec_box_u64(seed: u64, pattern: u64, f: impl Fn(Vec<Box<u64>>) -> Vec<Box<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_box_u64(s)); let mut o = Out::<()>::new(); sh_vec_box_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_box_box_u64(seed: u64, pattern: u64, f: impl Fn(Box<Box<u64>>) -> Box<Box<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_box_u64(s)); let mut o = Out::<()>::new(); sh_box_box_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_bnd_box_u64(seed: u64, pattern: u64, f: impl Fn(std::ops::Bound<Box<u64>>) -> std::ops::Bound<Box<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_bnd_box_u64(s)); let mut o = Out::<()>::new(); sh_bnd_box_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_box_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<Box<u64>, String>) -> Result<Box<u64>, String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_box_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); sh_res_box_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_box_u64_String(x: Result<Box<u64>, String>, room: u64) -> String { assert_eq!(room, 4242); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_box_u64_String(x: &mut Result<Box<u64>, String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_box_u64_String(s)); let mut o = Out::<()>::new(); sh_res_box_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_box_u64_String(seed: u64, pattern: u64) -> Result<Result<Box<u64>, String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_box_u64_String(s)) }

#[blood::visible]
pub fn arg_res_box_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<Box<u64>, String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_box_u64_String(s)) }

#[blood::visible]
pub fn answer_res_box_u64_String(mut f: impl FnMut() -> Result<Box<u64>, String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_box_u64_String(f: impl FnOnce() -> Result<Result<Box<u64>, String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_box_u64_String(f: impl Fn() -> Result<u64, Result<Box<u64>, String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_box_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<Box<u64>, String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_box_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_box_u64_String(f: Box<dyn FnOnce() -> Result<Box<u64>, String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_box_u64_String(x: Result<Box<u64>, String>, taken: u64) -> String { assert_eq!(taken, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_box_u64_String(x: Result<Box<u64>, String>, text: u64) -> String { assert_eq!(text, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_box_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_box_u64_String = std::collections::VecDeque<Result<Box<u64>, String>>;

#[blood::visible]
pub fn both_opt_bnd_u64(seed: u64, pattern: u64, f: impl Fn(Option<std::ops::Bound<u64>>) -> Option<std::ops::Bound<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_bnd_u64(s)); let mut o = Out::<()>::new(); sh_opt_bnd_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_arr_bnd_u64(seed: u64, pattern: u64, f: impl Fn([std::ops::Bound<u64>; 2]) -> [std::ops::Bound<u64>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_bnd_u64(s)); let mut o = Out::<()>::new(); sh_arr_bnd_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_vec_bnd_u64(seed: u64, pattern: u64, f: impl Fn(Vec<std::ops::Bound<u64>>) -> Vec<std::ops::Bound<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_bnd_u64(s)); let mut o = Out::<()>::new(); sh_vec_bnd_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_box_bnd_u64(seed: u64, pattern: u64, f: impl Fn(Box<std::ops::Bound<u64>>) -> Box<std::ops::Bound<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_bnd_u64(s)); let mut o = Out::<()>::new(); sh_box_bnd_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_bnd_bnd_u64(seed: u64, pattern: u64, f: impl Fn(std::ops::Bound<std::ops::Bound<u64>>) -> std::ops::Bound<std::ops::Bound<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_bnd_bnd_u64(s)); let mut o = Out::<()>::new(); sh_bnd_bnd_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_bnd_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<std::ops::Bound<u64>, String>) -> Result<std::ops::Bound<u64>, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_bnd_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); sh_res_bnd_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_bnd_u64_String(x: Result<std::ops::Bound<u64>, String>, state: u64) -> String { assert_eq!(state, 4242); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_bnd_u64_String(x: &mut Result<std::ops::Bound<u64>, String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_bnd_u64_String(s)); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_bnd_u64_String(seed: u64, pattern: u64) -> Result<Result<std::ops::Bound<u64>, String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_bnd_u64_String(s)) }

#[blood::visible]
pub fn error_res_bnd_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<std::ops::Bound<u64>, String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_bnd_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_bnd_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<std::ops::Bound<u64>, String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_bnd_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_ok_res_bnd_u64_String(f: impl FnOnce() -> Result<Result<std::ops::Bound<u64>, String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_bnd_u64_String(f: impl Fn() -> Result<u64, Result<std::ops::Bound<u64>, String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_bnd_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<std::ops::Bound<u64>, String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_bnd_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_bnd_u64_String(f: Box<dyn FnOnce() -> Result<std::ops::Bound<u64>, String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_bnd_u64_String(x: Result<std::ops::Bound<u64>, String>, words0: u64) -> String { assert_eq!(words0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_bnd_u64_String(x: Result<std::ops::Bound<u64>, String>, x_words: u64) -> String { assert_eq!(x_words, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_bnd_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_bnd_u64_String = std::collections::VecDeque<Result<std::ops::Bound<u64>, String>>;

#[blood::visible]
pub fn both_arr_res_u64_String(seed: u64, pattern: u64, f: impl Fn([Result<u64, String>; 2]) -> [Result<u64, String>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_res_u64_String(s)); let mut o = Out::<()>::new(); sh_arr_res_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn started_vec_res_u64_String(seed: u64, pattern: u64) -> Vec<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_vec_res_u64_String(s) }

#[blood::visible]
pub async fn awaited_box_res_u64_String(seed: u64, pattern: u64) -> Box<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_box_res_u64_String(s) }

#[blood::visible]
pub async fn started_box_res_u64_String(seed: u64, pattern: u64) -> Box<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_box_res_u64_String(s) }

#[blood::visible]
pub async fn awaited_bnd_res_u64_String(seed: u64, pattern: u64) -> std::ops::Bound<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_bnd_res_u64_String(s) }

#[blood::visible]
pub async fn started_bnd_res_u64_String(seed: u64, pattern: u64) -> std::ops::Bound<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_bnd_res_u64_String(s) }

#[blood::visible]
pub fn both_res_res_u64_String_String(seed: u64, pattern: u64, f: impl Fn(Result<Result<u64, String>, String>) -> Result<Result<u64, String>, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_res_u64_String_String(s)); let mut o = Out::<()>::new(); sh_res_res_u64_String_String(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_pair_opt_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut (Option<bool>, u64)) -> (Option<bool>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_opt_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); sh_pair_opt_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_opt_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut (Option<bool>, u64)) -> (Option<bool>, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_opt_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); sh_pair_opt_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_pair_opt_bool_u64(x: (Option<bool>, u64), size: u64) -> String { assert_eq!(size, 4242); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_pair_opt_bool_u64(x: &mut (Option<bool>, u64), seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_pair_opt_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(old, &mut o); o.text }

#[blood::visible]
pub fn answer_err_pair_opt_bool_u64(mut f: impl FnMut() -> Result<u64, (Option<bool>, u64)>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_pair_opt_bool_u64(f: Box<dyn Fn() -> (Option<bool>, u64) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_opt_bool_u64(x: (Option<bool>, u64), value_words: u64) -> String { assert_eq!(value_words, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_opt_bool_u64(x: (Option<bool>, u64), word0_0: u64) -> String { assert_eq!(word0_0, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_opt_bool_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_opt_bool_u64 = std::collections::VecDeque<(Option<bool>, u64)>;

#[blood::visible]
pub fn changed_both_opt_pair_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<(bool, u64)>) -> Option<(bool, u64)>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_pair_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); sh_opt_pair_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_opt_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Option<(bool, u64)>) -> Option<(bool, u64)> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_pair_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); sh_opt_pair_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_opt_pair_bool_u64(x: Option<(bool, u64)>, out: u64) -> String { assert_eq!(out, 4242); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_opt_pair_bool_u64(x: &mut Option<(bool, u64)>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_opt_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(old, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_opt_pair_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<(bool, u64)>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_pair_bool_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_opt_pair_bool_u64(f: impl FnOnce() -> Option<(bool, u64)>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_opt_pair_bool_u64(f: impl Fn() -> Result<Option<(bool, u64)>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_opt_pair_bool_u64(mut f: impl FnMut() -> Result<u64, Option<(bool, u64)>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_opt_pair_bool_u64(f: Box<dyn Fn() -> Option<(bool, u64)> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_opt_pair_bool_u64(x: Option<(bool, u64)>, size: u64) -> String { assert_eq!(size, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_opt_pair_bool_u64(x: Option<(bool, u64)>, sizes: u64) -> String { assert_eq!(sizes, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_pair_bool_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_opt_pair_bool_u64 = std::collections::VecDeque<Option<(bool, u64)>>;

#[blood::visible]
pub fn both_pair_u64_pair_bool_u64(seed: u64, pattern: u64, f: impl Fn((u64, (bool, u64))) -> (u64, (bool, u64))) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_u64_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((u64, (bool, u64))) -> (u64, (bool, u64)) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_pair_u64_pair_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut (u64, (bool, u64))) -> (u64, (bool, u64))) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_u64_pair_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); sh_pair_u64_pair_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_u64_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut (u64, (bool, u64))) -> (u64, (bool, u64)) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_u64_pair_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); sh_pair_u64_pair_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_pair_u64_pair_bool_u64(x: (u64, (bool, u64)), inner: u64) -> String { assert_eq!(inner, 4242); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_pair_u64_pair_bool_u64(seed: u64, pattern: u64) -> Result<(u64, (bool, u64)), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_u64_pair_bool_u64(s)) }

#[blood::visible]
pub fn arg_changed_pair_u64_pair_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut (u64, (bool, u64))) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_u64_pair_bool_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_pair_u64_pair_bool_u64(f: impl FnOnce() -> (u64, (bool, u64))) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_pair_u64_pair_bool_u64(f: impl Fn() -> Result<(u64, (bool, u64)), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_pair_u64_pair_bool_u64(mut f: impl FnMut() -> Result<u64, (u64, (bool, u64))>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_pair_u64_pair_bool_u64(f: Box<dyn Fn() -> (u64, (bool, u64)) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_u64_pair_bool_u64(x: (u64, (bool, u64)), part0_0: u64) -> String { assert_eq!(part0_0, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_u64_pair_bool_u64(x: (u64, (bool, u64)), parts: u64) -> String { assert_eq!(parts, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_u64_pair_bool_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_u64_pair_bool_u64 = std::collections::VecDeque<(u64, (bool, u64))>;

#[blood::visible]
pub fn both_arr_pair_bool_u64(seed: u64, pattern: u64, f: impl Fn([(bool, u64); 2]) -> [(bool, u64); 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_arr_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut([(bool, u64); 2]) -> [(bool, u64); 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_arr_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [(bool, u64); 2]) -> [(bool, u64); 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_pair_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); sh_arr_pair_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_arr_pair_bool_u64(x: [(bool, u64); 2], set: u64) -> String { assert_eq!(set, 4242); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn change_arr_pair_bool_u64(x: &mut [(bool, u64); 2], seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_arr_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(old, &mut o); o.text }

#[blood::visible]
pub fn result_arr_pair_bool_u64(seed: u64, pattern: u64) -> [(bool, u64); 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_pair_bool_u64(s) }

#[blood::visible]
pub fn fallible_arr_pair_bool_u64(seed: u64, pattern: u64) -> Result<[(bool, u64); 2], String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_arr_pair_bool_u64(s)) }

#[blood::visible]
pub fn arg_changed_arr_pair_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [(bool, u64); 2]) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_pair_bool_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_arr_pair_bool_u64(f: impl FnOnce() -> [(bool, u64); 2]) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_arr_pair_bool_u64(f: impl Fn() -> Result<[(bool, u64); 2], String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_arr_pair_bool_u64(mut f: impl FnMut() -> Result<u64, [(bool, u64); 2]>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_arr_pair_bool_u64(f: Box<dyn Fn() -> [(bool, u64); 2] + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_arr_pair_bool_u64(x: [(bool, u64); 2], value: u64) -> String { assert_eq!(value, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_arr_pair_bool_u64(x: [(bool, u64); 2], value_words: u64) -> String { assert_eq!(value_words, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_pair_bool_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_arr_pair_bool_u64 = std::collections::VecDeque<[(bool, u64); 2]>;

#[blood::visible]
pub fn changed_both_pair_arr_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut ([bool; 2], u64)) -> ([bool; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_arr_bool_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); sh_pair_arr_bool_u64(y, &mut o); o.text }

#[blood::visible]
pub fn change_pair_arr_bool_u64(x: &mut ([bool; 2], u64), seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_pair_arr_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(old, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_pair_arr_bool_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut ([bool; 2], u64)) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_arr_bool_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_pair_arr_bool_u64(f: impl FnOnce() -> ([bool; 2], u64)) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_pair_arr_bool_u64(f: impl Fn() -> Result<([bool; 2], u64), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_pair_arr_bool_u64(seed: u64, pattern: u64, f: Box<dyn FnOnce(([bool; 2], u64)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_arr_bool_u64(s)) }

#[blood::visible]
pub fn kept_answer_pair_arr_bool_u64(f: Box<dyn Fn() -> ([bool; 2], u64) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_arr_bool_u64(x: ([bool; 2], u64), one: u64) -> String { assert_eq!(one, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_arr_bool_u64(x: ([bool; 2], u64), out: u64) -> String { assert_eq!(out, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_arr_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_arr_bool_u64(seed: u64, pattern: u64) -> ([bool; 2], u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_bool_u64(s) }

#[blood::visible]
pub async fn started_pair_arr_bool_u64(seed: u64, pattern: u64) -> ([bool; 2], u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_bool_u64(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_arr_bool_u64 = std::collections::VecDeque<([bool; 2], u64)>;

#[blood::visible]
pub fn both_pair_opt_char_u64(seed: u64, pattern: u64, f: impl Fn((Option<char>, u64)) -> (Option<char>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_char_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_char_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_char_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(char, u64), String>) -> Result<(char, u64), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_char_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); sh_res_pair_char_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_pair_char_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(char, u64), String>) -> Result<(char, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_char_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); sh_res_pair_char_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_char_u64_String(x: Result<(char, u64), String>, set: u64) -> String { assert_eq!(set, 4242); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_char_u64_String(x: &mut Result<(char, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_char_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_char_u64_String(seed: u64, pattern: u64) -> Result<Result<(char, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_char_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_char_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(char, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_char_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_char_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<(char, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_char_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_char_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(char, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_char_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_char_u64_String(mut f: impl FnMut() -> Result<(char, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_char_u64_String(f: impl FnOnce() -> Result<Result<(char, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_char_u64_String(f: impl Fn() -> Result<u64, Result<(char, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_char_u64_String(x: Result<(char, u64), String>, token: u64) -> String { assert_eq!(token, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_char_u64_String(x: Result<(char, u64), String>, value: u64) -> String { assert_eq!(value, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_char_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_char_u64_String = std::collections::VecDeque<Result<(char, u64), String>>;

#[blood::visible]
pub fn both_pair_box_char_u64(seed: u64, pattern: u64, f: impl Fn((Box<char>, u64)) -> (Box<char>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_char_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_char_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_char_u64(seed: u64, pattern: u64, f: impl Fn((std::ops::Bound<char>, u64)) -> (std::ops::Bound<char>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_char_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_char_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_char_String_u64(seed: u64, pattern: u64) -> (Result<char, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_char_String_u64(s) }

#[blood::visible]
pub async fn awaited_pair_res_char_String_u64(seed: u64, pattern: u64) -> (Result<char, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_char_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_f64_u64(seed: u64, pattern: u64, f: impl Fn((Option<f64>, u64)) -> (Option<f64>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_f64_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_res_pair_f64_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(f64, u64), String>) -> Result<(f64, u64), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_f64_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); sh_res_pair_f64_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_pair_f64_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(f64, u64), String>) -> Result<(f64, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_f64_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); sh_res_pair_f64_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_f64_u64_String(x: Result<(f64, u64), String>, answer: u64) -> String { assert_eq!(answer, 4242); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_f64_u64_String(x: &mut Result<(f64, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_f64_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_f64_u64_String(seed: u64, pattern: u64) -> Result<Result<(f64, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_f64_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_f64_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(f64, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_f64_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_f64_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<(f64, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_f64_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_f64_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(f64, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_f64_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_f64_u64_String(mut f: impl FnMut() -> Result<(f64, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_f64_u64_String(f: impl FnOnce() -> Result<Result<(f64, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_f64_u64_String(f: impl Fn() -> Result<u64, Result<(f64, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_f64_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<(f64, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_f64_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_f64_u64_String(f: Box<dyn FnOnce() -> Result<(f64, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_f64_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_f64_u64_String = std::collections::VecDeque<Result<(f64, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_f64_u64(seed: u64, pattern: u64, f: impl Fn(([f64; 2], u64)) -> ([f64; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_f64_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_f64_u64(seed: u64, pattern: u64, f: impl Fn((Vec<f64>, u64)) -> (Vec<f64>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_f64_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_res_f64_String_u64(seed: u64, pattern: u64) -> (Result<f64, String>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_f64_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_f64_String_u64(seed: u64, pattern: u64) -> (Result<f64, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_f64_String_u64(s) }

#[blood::visible]
pub fn changed_both_res_pair_unit_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<((), u64), String>) -> Result<((), u64), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_unit_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); sh_res_pair_unit_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_pair_unit_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<((), u64), String>) -> Result<((), u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_unit_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); sh_res_pair_unit_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_unit_u64_String(x: Result<((), u64), String>, one: u64) -> String { assert_eq!(one, 4242); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_unit_u64_String(x: &mut Result<((), u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_unit_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_unit_u64_String(seed: u64, pattern: u64) -> Result<Result<((), u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_unit_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_unit_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<((), u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_unit_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_unit_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<((), u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_unit_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_unit_u64_String(mut f: impl FnMut() -> Result<((), u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_unit_u64_String(f: impl FnOnce() -> Result<Result<((), u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_unit_u64_String(f: impl Fn() -> Result<u64, Result<((), u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_unit_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<((), u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_unit_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_unit_u64_String(f: Box<dyn FnOnce() -> Result<((), u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_unit_u64_String(x: Result<((), u64), String>, sent: u64) -> String { assert_eq!(sent, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_unit_u64_String(x: Result<((), u64), String>, set: u64) -> String { assert_eq!(set, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_unit_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_unit_u64(seed: u64, pattern: u64, f: impl Fn((Vec<()>, u64)) -> (Vec<()>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_unit_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_unit_u64(seed: u64, pattern: u64, f: impl Fn((Box<()>, u64)) -> (Box<()>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_unit_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_unit_u64(seed: u64, pattern: u64, f: impl Fn((std::ops::Bound<()>, u64)) -> (std::ops::Bound<()>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_unit_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_unit_String_u64(seed: u64, pattern: u64) -> (Result<(), String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_unit_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_unit_String_u64(seed: u64, pattern: u64) -> (Result<(), String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_unit_String_u64(s) }

#[blood::visible]
pub fn changed_both_res_pair_Ordering_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::cmp::Ordering, u64), String>) -> Result<(std::cmp::Ordering, u64), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Ordering_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); sh_res_pair_Ordering_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_pair_Ordering_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::cmp::Ordering, u64), String>) -> Result<(std::cmp::Ordering, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Ordering_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); sh_res_pair_Ordering_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Ordering_u64_String(x: Result<(std::cmp::Ordering, u64), String>, text: u64) -> String { assert_eq!(text, 4242); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Ordering_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::cmp::Ordering, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Ordering_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Ordering_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::cmp::Ordering, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Ordering_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Ordering_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<(std::cmp::Ordering, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Ordering_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Ordering_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::cmp::Ordering, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Ordering_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Ordering_u64_String(mut f: impl FnMut() -> Result<(std::cmp::Ordering, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Ordering_u64_String(f: impl FnOnce() -> Result<Result<(std::cmp::Ordering, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Ordering_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<(std::cmp::Ordering, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Ordering_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Ordering_u64_String(f: Box<dyn FnOnce() -> Result<(std::cmp::Ordering, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Ordering_u64_String(x: Result<(std::cmp::Ordering, u64), String>, a1: u64) -> String { assert_eq!(a1, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Ordering_u64_String(x: Result<(std::cmp::Ordering, u64), String>, answer: u64) -> String { assert_eq!(answer, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Ordering_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Ordering_u64_String = std::collections::VecDeque<Result<(std::cmp::Ordering, u64), String>>;

#[blood::visible]
pub fn both_pair_vec_Ordering_u64(seed: u64, pattern: u64, f: impl Fn((Vec<std::cmp::Ordering>, u64)) -> (Vec<std::cmp::Ordering>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Ordering_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Ordering_u64(seed: u64, pattern: u64, f: impl Fn((Box<std::cmp::Ordering>, u64)) -> (Box<std::cmp::Ordering>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Ordering_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Ordering_u64(seed: u64, pattern: u64, f: impl Fn((std::ops::Bound<std::cmp::Ordering>, u64)) -> (std::ops::Bound<std::cmp::Ordering>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Ordering_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Ordering_String_u64(seed: u64, pattern: u64) -> (Result<std::cmp::Ordering, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Ordering_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Ordering_String_u64(seed: u64, pattern: u64) -> (Result<std::cmp::Ordering, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Ordering_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Duration_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::time::Duration, u64), String>) -> Result<(std::time::Duration, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Duration_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); sh_res_pair_Duration_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Duration_u64_String(x: Result<(std::time::Duration, u64), String>, held: u64) -> String { assert_eq!(held, 4242); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Duration_u64_String(x: &mut Result<(std::time::Duration, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Duration_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Duration_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::time::Duration, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Duration_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Duration_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::time::Duration, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Duration_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Duration_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<(std::time::Duration, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Duration_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Duration_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::time::Duration, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Duration_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Duration_u64_String(mut f: impl FnMut() -> Result<(std::time::Duration, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Duration_u64_String(f: impl FnOnce() -> Result<Result<(std::time::Duration, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Duration_u64_String(f: impl Fn() -> Result<u64, Result<(std::time::Duration, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Duration_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<(std::time::Duration, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Duration_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Duration_u64_String(f: Box<dyn FnOnce() -> Result<(std::time::Duration, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Duration_u64_String(x: Result<(std::time::Duration, u64), String>, number: u64) -> String { assert_eq!(number, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Duration_u64_String(x: Result<(std::time::Duration, u64), String>, one: u64) -> String { assert_eq!(one, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Duration_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Duration_u64_String = std::collections::VecDeque<Result<(std::time::Duration, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Duration_u64(seed: u64, pattern: u64, f: impl Fn(([std::time::Duration; 2], u64)) -> ([std::time::Duration; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Duration_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Duration_u64(seed: u64, pattern: u64, f: impl Fn((Vec<std::time::Duration>, u64)) -> (Vec<std::time::Duration>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Duration_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Duration_u64(seed: u64, pattern: u64, f: impl Fn((Box<std::time::Duration>, u64)) -> (Box<std::time::Duration>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Duration_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Duration_u64(seed: u64, pattern: u64, f: impl Fn((std::ops::Bound<std::time::Duration>, u64)) -> (std::ops::Bound<std::time::Duration>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Duration_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Duration_String_u64(seed: u64, pattern: u64) -> (Result<std::time::Duration, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Duration_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Duration_String_u64(seed: u64, pattern: u64) -> (Result<std::time::Duration, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Duration_String_u64(s) }

#[blood::visible]
pub fn both_pair_opt_String_u64(seed: u64, pattern: u64, f: impl Fn((Option<String>, u64)) -> (Option<String>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_opt_pair_u64_String(seed: u64, pattern: u64, f: impl Fn(Option<(u64, String)>) -> Option<(u64, String)>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_pair_u64_String(s)); let mut o = Out::<()>::new(); sh_opt_pair_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_arr_String_u64(seed: u64, pattern: u64, f: impl Fn(([String; 2], u64)) -> ([String; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_String_u64(seed: u64, pattern: u64, f: impl Fn((Vec<String>, u64)) -> (Vec<String>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_String_u64(seed: u64, pattern: u64, f: impl Fn((Box<String>, u64)) -> (Box<String>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_String_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<String>, u64)) -> (std::ops::Bound<String>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_res_String_String_u64(seed: u64, pattern: u64, f: impl FnOnce((Result<String, String>, u64)) -> (Result<String, String>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_res_String_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_res_String_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_pair_VecU64_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(Vec<u64>, u64), String>) -> Result<(Vec<u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_VecU64_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); sh_res_pair_VecU64_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_VecU64_u64_String(x: Result<(Vec<u64>, u64), String>, words: u64) -> String { assert_eq!(words, 4242); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_VecU64_u64_String(seed: u64, pattern: u64) -> Result<Result<(Vec<u64>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_VecU64_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_VecU64_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(Vec<u64>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_VecU64_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_VecU64_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(Vec<u64>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_VecU64_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_VecU64_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(Vec<u64>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_VecU64_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_VecU64_u64_String(f: impl Fn() -> Result<(Vec<u64>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_VecU64_u64_String(mut f: impl FnMut() -> Result<Result<(Vec<u64>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_VecU64_u64_String(f: impl FnOnce() -> Result<u64, Result<(Vec<u64>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_VecU64_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Vec<u64>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_VecU64_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_VecU64_u64_String(mut f: Box<dyn FnMut() -> Result<(Vec<u64>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_VecU64_u64_String(x: Result<(Vec<u64>, u64), String>, given0: u64) -> String { assert_eq!(given0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_VecU64_u64_String(x: Result<(Vec<u64>, u64), String>, given_words: u64) -> String { assert_eq!(given_words, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_VecU64_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_VecU64_u64_String = std::collections::VecDeque<Result<(Vec<u64>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_VecU64_u64(seed: u64, pattern: u64, f: impl FnOnce(([Vec<u64>; 2], u64)) -> ([Vec<u64>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_VecU64_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<Vec<u64>>, u64)) -> (Vec<Vec<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_VecU64_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Vec<u64>>, u64)) -> (Box<Vec<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_VecU64_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<Vec<u64>>, u64)) -> (std::ops::Bound<Vec<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_VecU64_String_u64(seed: u64, pattern: u64) -> (Result<Vec<u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_VecU64_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_VecU64_String_u64(seed: u64, pattern: u64) -> (Result<Vec<u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_VecU64_String_u64(s) }

#[blood::visible]
pub fn changed_both_res_pair_VecString_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(Vec<String>, u64), String>) -> Result<(Vec<String>, u64), String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_VecString_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); sh_res_pair_VecString_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_res_pair_VecString_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(Vec<String>, u64), String>) -> Result<(Vec<String>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_VecString_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); sh_res_pair_VecString_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_VecString_u64_String(x: &mut Result<(Vec<String>, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_VecString_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_VecString_u64_String(seed: u64, pattern: u64) -> Result<Result<(Vec<String>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_VecString_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_VecString_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(Vec<String>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_VecString_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_VecString_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(Vec<String>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_VecString_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_VecString_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(Vec<String>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_VecString_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_VecString_u64_String(f: impl Fn() -> Result<(Vec<String>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_VecString_u64_String(mut f: impl FnMut() -> Result<Result<(Vec<String>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_VecString_u64_String(f: impl FnOnce() -> Result<u64, Result<(Vec<String>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_VecString_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Vec<String>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_VecString_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_VecString_u64_String(mut f: Box<dyn FnMut() -> Result<(Vec<String>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_VecString_u64_String(x: Result<(Vec<String>, u64), String>, place0: u64) -> String { assert_eq!(place0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_VecString_u64_String(x: Result<(Vec<String>, u64), String>, reply: u64) -> String { assert_eq!(reply, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_VecString_u64_String = std::collections::VecDeque<Result<(Vec<String>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_VecString_u64(seed: u64, pattern: u64, f: impl FnOnce(([Vec<String>; 2], u64)) -> ([Vec<String>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_VecString_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_VecString_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<Vec<String>>, u64)) -> (Vec<Vec<String>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_VecString_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_VecString_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Vec<String>>, u64)) -> (Box<Vec<String>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_VecString_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_VecString_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<Vec<String>>, u64)) -> (std::ops::Bound<Vec<String>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_VecString_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_VecString_String_u64(seed: u64, pattern: u64) -> (Result<Vec<String>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_VecString_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_VecString_String_u64(seed: u64, pattern: u64) -> (Result<Vec<String>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_VecString_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_ArcNums_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::sync::Arc<Vec<u64>>, u64), String>) -> Result<(std::sync::Arc<Vec<u64>>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_ArcNums_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); sh_res_pair_ArcNums_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_ArcNums_u64_String(x: Result<(std::sync::Arc<Vec<u64>>, u64), String>, slot: u64) -> String { assert_eq!(slot, 4242); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_ArcNums_u64_String(x: &mut Result<(std::sync::Arc<Vec<u64>>, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_ArcNums_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_ArcNums_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::sync::Arc<Vec<u64>>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_ArcNums_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_ArcNums_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::sync::Arc<Vec<u64>>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_ArcNums_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_ArcNums_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::sync::Arc<Vec<u64>>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_ArcNums_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_ArcNums_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::sync::Arc<Vec<u64>>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_ArcNums_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_ArcNums_u64_String(f: impl Fn() -> Result<(std::sync::Arc<Vec<u64>>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_ArcNums_u64_String(mut f: impl FnMut() -> Result<Result<(std::sync::Arc<Vec<u64>>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_ArcNums_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::sync::Arc<Vec<u64>>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_ArcNums_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::sync::Arc<Vec<u64>>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_ArcNums_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_ArcNums_u64_String(mut f: Box<dyn FnMut() -> Result<(std::sync::Arc<Vec<u64>>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_ArcNums_u64_String(x: Result<(std::sync::Arc<Vec<u64>>, u64), String>, word0_0: u64) -> String { assert_eq!(word0_0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_ArcNums_u64_String(x: Result<(std::sync::Arc<Vec<u64>>, u64), String>, words: u64) -> String { assert_eq!(words, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_ArcNums_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_ArcNums_u64_String = std::collections::VecDeque<Result<(std::sync::Arc<Vec<u64>>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_ArcNums_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::sync::Arc<Vec<u64>>; 2], u64)) -> ([std::sync::Arc<Vec<u64>>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_ArcNums_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_ArcNums_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_ArcNums_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::sync::Arc<Vec<u64>>>, u64)) -> (Vec<std::sync::Arc<Vec<u64>>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_ArcNums_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_ArcNums_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_ArcNums_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::sync::Arc<Vec<u64>>>, u64)) -> (Box<std::sync::Arc<Vec<u64>>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_ArcNums_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_ArcNums_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_ArcNums_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::sync::Arc<Vec<u64>>>, u64)) -> (std::ops::Bound<std::sync::Arc<Vec<u64>>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_ArcNums_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_ArcNums_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_ArcNums_String_u64(seed: u64, pattern: u64) -> (Result<std::sync::Arc<Vec<u64>>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_ArcNums_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_ArcNums_String_u64(seed: u64, pattern: u64) -> (Result<std::sync::Arc<Vec<u64>>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_ArcNums_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Keyed_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>) -> Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Keyed_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); sh_res_pair_Keyed_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Keyed_u64_String(x: Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, call: u64) -> String { assert_eq!(call, 4242); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Keyed_u64_String(x: &mut Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Keyed_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Keyed_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Keyed_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Keyed_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Keyed_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Keyed_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Keyed_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Keyed_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Keyed_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Keyed_u64_String(f: impl Fn() -> Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Keyed_u64_String(mut f: impl FnMut() -> Result<Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Keyed_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Keyed_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Keyed_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Keyed_u64_String(mut f: Box<dyn FnMut() -> Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Keyed_u64_String(x: Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, len: u64) -> String { assert_eq!(len, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Keyed_u64_String(x: Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>, lent: u64) -> String { assert_eq!(lent, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Keyed_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Keyed_u64_String = std::collections::VecDeque<Result<(std::collections::BTreeMap<[u8; 2], u64>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Keyed_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::collections::BTreeMap<[u8; 2], u64>; 2], u64)) -> ([std::collections::BTreeMap<[u8; 2], u64>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Keyed_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Keyed_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Keyed_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> (Vec<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Keyed_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Keyed_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Keyed_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> (Box<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Keyed_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Keyed_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Keyed_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> (std::ops::Bound<std::collections::BTreeMap<[u8; 2], u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Keyed_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Keyed_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Keyed_String_u64(seed: u64, pattern: u64) -> (Result<std::collections::BTreeMap<[u8; 2], u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Keyed_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Keyed_String_u64(seed: u64, pattern: u64) -> (Result<std::collections::BTreeMap<[u8; 2], u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Keyed_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Plain_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(Plain, u64), String>) -> Result<(Plain, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Plain_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); sh_res_pair_Plain_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Plain_u64_String(x: Result<(Plain, u64), String>, part0_0: u64) -> String { assert_eq!(part0_0, 4242); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Plain_u64_String(x: &mut Result<(Plain, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Plain_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Plain_u64_String(seed: u64, pattern: u64) -> Result<Result<(Plain, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Plain_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Plain_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(Plain, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Plain_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Plain_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(Plain, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Plain_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Plain_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(Plain, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Plain_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Plain_u64_String(f: impl Fn() -> Result<(Plain, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Plain_u64_String(mut f: impl FnMut() -> Result<Result<(Plain, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Plain_u64_String(f: impl FnOnce() -> Result<u64, Result<(Plain, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Plain_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Plain, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Plain_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Plain_u64_String(mut f: Box<dyn FnMut() -> Result<(Plain, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Plain_u64_String(x: Result<(Plain, u64), String>, sizes: u64) -> String { assert_eq!(sizes, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Plain_u64_String(x: Result<(Plain, u64), String>, slot: u64) -> String { assert_eq!(slot, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Plain_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Plain_u64_String = std::collections::VecDeque<Result<(Plain, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Plain_u64(seed: u64, pattern: u64, f: impl FnOnce(([Plain; 2], u64)) -> ([Plain; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Plain_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Plain_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<Plain>, u64)) -> (Vec<Plain>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Plain_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Plain_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Plain>, u64)) -> (Box<Plain>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Plain_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Plain_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<Plain>, u64)) -> (std::ops::Bound<Plain>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Plain_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Plain_String_u64(seed: u64, pattern: u64) -> (Result<Plain, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Plain_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Plain_String_u64(seed: u64, pattern: u64) -> (Result<Plain, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Plain_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Owned_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(Owned, u64), String>) -> Result<(Owned, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Owned_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); sh_res_pair_Owned_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Owned_u64_String(x: Result<(Owned, u64), String>, token: u64) -> String { assert_eq!(token, 4242); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Owned_u64_String(x: &mut Result<(Owned, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Owned_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Owned_u64_String(seed: u64, pattern: u64) -> Result<Result<(Owned, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Owned_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Owned_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(Owned, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Owned_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Owned_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(Owned, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Owned_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Owned_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(Owned, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Owned_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Owned_u64_String(f: impl Fn() -> Result<(Owned, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Owned_u64_String(mut f: impl FnMut() -> Result<Result<(Owned, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Owned_u64_String(f: impl FnOnce() -> Result<u64, Result<(Owned, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Owned_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Owned, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Owned_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Owned_u64_String(mut f: Box<dyn FnMut() -> Result<(Owned, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Owned_u64_String(x: Result<(Owned, u64), String>, boxed: u64) -> String { assert_eq!(boxed, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Owned_u64_String(x: Result<(Owned, u64), String>, call: u64) -> String { assert_eq!(call, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Owned_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Owned_u64_String = std::collections::VecDeque<Result<(Owned, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Owned_u64(seed: u64, pattern: u64, f: impl FnOnce(([Owned; 2], u64)) -> ([Owned; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Owned_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Owned_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<Owned>, u64)) -> (Vec<Owned>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Owned_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Owned_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Owned>, u64)) -> (Box<Owned>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Owned_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Owned_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<Owned>, u64)) -> (std::ops::Bound<Owned>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Owned_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Owned_String_u64(seed: u64, pattern: u64) -> (Result<Owned, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Owned_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Owned_String_u64(seed: u64, pattern: u64) -> (Result<Owned, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Owned_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Enum_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(Enum, u64), String>) -> Result<(Enum, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Enum_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); sh_res_pair_Enum_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Enum_u64_String(x: Result<(Enum, u64), String>, inner: u64) -> String { assert_eq!(inner, 4242); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Enum_u64_String(x: &mut Result<(Enum, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Enum_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Enum_u64_String(seed: u64, pattern: u64) -> Result<Result<(Enum, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Enum_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Enum_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(Enum, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Enum_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Enum_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(Enum, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Enum_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Enum_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(Enum, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Enum_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Enum_u64_String(f: impl Fn() -> Result<(Enum, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Enum_u64_String(mut f: impl FnMut() -> Result<Result<(Enum, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Enum_u64_String(f: impl FnOnce() -> Result<u64, Result<(Enum, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Enum_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Enum, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Enum_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Enum_u64_String(mut f: Box<dyn FnMut() -> Result<(Enum, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Enum_u64_String(x: Result<(Enum, u64), String>, owner: u64) -> String { assert_eq!(owner, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Enum_u64_String(x: Result<(Enum, u64), String>, part0_0: u64) -> String { assert_eq!(part0_0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Enum_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Enum_u64_String = std::collections::VecDeque<Result<(Enum, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Enum_u64(seed: u64, pattern: u64, f: impl FnOnce(([Enum; 2], u64)) -> ([Enum; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Enum_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Enum_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<Enum>, u64)) -> (Vec<Enum>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Enum_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Enum_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Enum>, u64)) -> (Box<Enum>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Enum_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Enum_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<Enum>, u64)) -> (std::ops::Bound<Enum>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Enum_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Enum_String_u64(seed: u64, pattern: u64) -> (Result<Enum, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Enum_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Enum_String_u64(seed: u64, pattern: u64) -> (Result<Enum, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Enum_String_u64(s) }

#[blood::visible]
pub fn fallible_res_pair_Copied_u64_String(seed: u64, pattern: u64) -> Result<Result<(Copied, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Copied_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Copied_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(Copied, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Copied_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_Copied_u64_String(f: impl Fn() -> Result<(Copied, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Copied_u64_String(mut f: impl FnMut() -> Result<Result<(Copied, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Copied_u64_String(f: impl FnOnce() -> Result<u64, Result<(Copied, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Copied_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Copied, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Copied_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Copied_u64_String(mut f: Box<dyn FnMut() -> Result<(Copied, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Copied_u64_String(x: Result<(Copied, u64), String>, to: u64) -> String { assert_eq!(to, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Copied_u64_String(x: Result<(Copied, u64), String>, token: u64) -> String { assert_eq!(token, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Copied_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Copied_u64_String = std::collections::VecDeque<Result<(Copied, u64), String>>;

#[blood::visible]
pub fn both_pair_vec_Copied_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<Copied>, u64)) -> (Vec<Copied>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Copied_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Copied_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Copied_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Copied>, u64)) -> (Box<Copied>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Copied_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Copied_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Copied_String_u64(seed: u64, pattern: u64) -> (Result<Copied, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Copied_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Copied_String_u64(seed: u64, pattern: u64) -> (Result<Copied, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Copied_String_u64(s) }

#[blood::visible]
pub fn change_res_pair_Tag_u64_String<T>(x: &mut Result<(Tag<T>, u64), String>, seed: u64, pattern: u64) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Tag_u64_String(s)); let mut o = Out::new(); sh_res_pair_Tag_u64_String(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn fallible_res_pair_Tag_u64_String<T>(seed: u64, pattern: u64) -> Result<Result<(Tag<T>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); Ok(mk_res_pair_Tag_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Tag_u64_String<T>(seed: u64, pattern: u64) -> Result<u64, Result<(Tag<T>, u64), String>> { let s = &mut Src::new(seed, pattern); Err(mk_res_pair_Tag_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Tag_u64_String<T>(seed: u64, pattern: u64, mut f: impl FnMut(Result<(Tag<T>, u64), String>) -> String) -> String { let s = &mut Src::new(seed, pattern); f(mk_res_pair_Tag_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_Tag_u64_String<T>(f: impl Fn() -> Result<(Tag<T>, u64), String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_res_pair_Tag_u64_String<T>(mut f: impl FnMut() -> Result<Result<(Tag<T>, u64), String>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_res_pair_Tag_u64_String<T>(f: impl FnOnce() -> Result<u64, Result<(Tag<T>, u64), String>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_res_pair_Tag_u64_String<T: Send + 'static>(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(Tag<T>, u64), String>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); f(mk_res_pair_Tag_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Tag_u64_String<T: Send + 'static>(mut f: Box<dyn FnMut() -> Result<(Tag<T>, u64), String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_res_pair_Tag_u64_String<T>(x: Result<(Tag<T>, u64), String>, i: u64) -> (String, Vec<T>) { assert_eq!(i, 4242); turn().await; let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_res_pair_Tag_u64_String<T: Send + 'static>(x: Result<(Tag<T>, u64), String>, inner: u64) -> (String, Vec<T>) { assert_eq!(inner, 4242); turn().await; let mut o = Out::new(); sh_res_pair_Tag_u64_String(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Tag_u64_String<T> = std::collections::VecDeque<Result<(Tag<T>, u64), String>>;

#[blood::visible]
pub fn both_pair_vec_Tag_u64<T>(seed: u64, pattern: u64, f: impl FnOnce((Vec<Tag<T>>, u64)) -> (Vec<Tag<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let x = f(mk_pair_vec_Tag_u64(s)); let mut o = Out::new(); sh_pair_vec_Tag_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_box_Tag_u64<T>(seed: u64, pattern: u64, f: impl FnOnce((Box<Tag<T>>, u64)) -> (Box<Tag<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); let x = f(mk_pair_box_Tag_u64(s)); let mut o = Out::new(); sh_pair_box_Tag_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn started_pair_res_Tag_String_u64<T: Send + 'static>(seed: u64, pattern: u64) -> (Result<Tag<T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); mk_pair_res_Tag_String_u64(s) }

#[blood::visible]
pub fn param_res_pair_Obj_u64_String(x: Result<(Obj, u64), String>, n: u64) -> String { assert_eq!(n, 4242); let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn arg_res_pair_Obj_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<(Obj, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Obj_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_Obj_u64_String(mut f: impl FnMut() -> Result<(Obj, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Obj_u64_String(f: impl FnOnce() -> Result<Result<(Obj, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Obj_u64_String(f: impl Fn() -> Result<u64, Result<(Obj, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Obj_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<(Obj, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Obj_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Obj_u64_String(f: Box<dyn FnOnce() -> Result<(Obj, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Obj_u64_String(x: Result<(Obj, u64), String>, room: u64) -> String { assert_eq!(room, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Obj_u64_String(x: Result<(Obj, u64), String>, run: u64) -> String { assert_eq!(run, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Obj_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Obj_u64_String = std::collections::VecDeque<Result<(Obj, u64), String>>;

#[blood::visible]
pub fn both_pair_vec_Obj_u64(seed: u64, pattern: u64, mut f: impl FnMut((Vec<Obj>, u64)) -> (Vec<Obj>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Obj_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Obj_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Obj_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<Obj>, u64)) -> (Box<Obj>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Obj_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Obj_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Obj_String_u64(seed: u64, pattern: u64) -> (Result<Obj, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Obj_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Obj_String_u64(seed: u64, pattern: u64) -> (Result<Obj, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Obj_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_NonZero_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::num::NonZero<u32>, u64), String>) -> Result<(std::num::NonZero<u32>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_NonZero_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); sh_res_pair_NonZero_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_NonZero_u64_String(x: Result<(std::num::NonZero<u32>, u64), String>, need: u64) -> String { assert_eq!(need, 4242); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_NonZero_u64_String(x: &mut Result<(std::num::NonZero<u32>, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_NonZero_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_NonZero_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::num::NonZero<u32>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_NonZero_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_NonZero_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::num::NonZero<u32>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_NonZero_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_NonZero_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::num::NonZero<u32>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_NonZero_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_NonZero_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::num::NonZero<u32>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_NonZero_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_NonZero_u64_String(f: impl Fn() -> Result<(std::num::NonZero<u32>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_NonZero_u64_String(mut f: impl FnMut() -> Result<Result<(std::num::NonZero<u32>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_NonZero_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::num::NonZero<u32>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_NonZero_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::num::NonZero<u32>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_NonZero_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_NonZero_u64_String(mut f: Box<dyn FnMut() -> Result<(std::num::NonZero<u32>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_NonZero_u64_String(x: Result<(std::num::NonZero<u32>, u64), String>, run: u64) -> String { assert_eq!(run, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_NonZero_u64_String(x: Result<(std::num::NonZero<u32>, u64), String>, said: u64) -> String { assert_eq!(said, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_NonZero_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_NonZero_u64_String = std::collections::VecDeque<Result<(std::num::NonZero<u32>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_NonZero_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::num::NonZero<u32>; 2], u64)) -> ([std::num::NonZero<u32>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_NonZero_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_NonZero_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_NonZero_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::num::NonZero<u32>>, u64)) -> (Vec<std::num::NonZero<u32>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_NonZero_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_NonZero_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_NonZero_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::num::NonZero<u32>>, u64)) -> (Box<std::num::NonZero<u32>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_NonZero_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_NonZero_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_NonZero_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::num::NonZero<u32>>, u64)) -> (std::ops::Bound<std::num::NonZero<u32>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_NonZero_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_NonZero_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_NonZero_String_u64(seed: u64, pattern: u64) -> (Result<std::num::NonZero<u32>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_NonZero_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_NonZero_String_u64(seed: u64, pattern: u64) -> (Result<std::num::NonZero<u32>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_NonZero_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Range_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::ops::Range<u64>, u64), String>) -> Result<(std::ops::Range<u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Range_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); sh_res_pair_Range_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Range_u64_String(x: Result<(std::ops::Range<u64>, u64), String>, status: u64) -> String { assert_eq!(status, 4242); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Range_u64_String(x: &mut Result<(std::ops::Range<u64>, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Range_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Range_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::ops::Range<u64>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Range_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Range_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::ops::Range<u64>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Range_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Range_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::ops::Range<u64>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Range_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Range_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::ops::Range<u64>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Range_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Range_u64_String(f: impl Fn() -> Result<(std::ops::Range<u64>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Range_u64_String(mut f: impl FnMut() -> Result<Result<(std::ops::Range<u64>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Range_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::ops::Range<u64>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Range_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::ops::Range<u64>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Range_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Range_u64_String(mut f: Box<dyn FnMut() -> Result<(std::ops::Range<u64>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Range_u64_String(x: Result<(std::ops::Range<u64>, u64), String>, x_words: u64) -> String { assert_eq!(x_words, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Range_u64_String(x: Result<(std::ops::Range<u64>, u64), String>, a0: u64) -> String { assert_eq!(a0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Range_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Range_u64_String = std::collections::VecDeque<Result<(std::ops::Range<u64>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Range_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::ops::Range<u64>; 2], u64)) -> ([std::ops::Range<u64>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Range_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Range_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Range_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::ops::Range<u64>>, u64)) -> (Vec<std::ops::Range<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Range_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Range_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Range_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::ops::Range<u64>>, u64)) -> (Box<std::ops::Range<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Range_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Range_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Range_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::ops::Range<u64>>, u64)) -> (std::ops::Bound<std::ops::Range<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Range_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Range_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Range_String_u64(seed: u64, pattern: u64) -> (Result<std::ops::Range<u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Range_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Range_String_u64(seed: u64, pattern: u64) -> (Result<std::ops::Range<u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Range_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_U128_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(u128, u64), String>) -> Result<(u128, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_U128_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); sh_res_pair_U128_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_U128_u64_String(x: Result<(u128, u64), String>, given0: u64) -> String { assert_eq!(given0, 4242); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_U128_u64_String(x: &mut Result<(u128, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_U128_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_U128_u64_String(seed: u64, pattern: u64) -> Result<Result<(u128, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_U128_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_U128_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(u128, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_U128_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_U128_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(u128, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_U128_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_U128_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(u128, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_U128_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_U128_u64_String(f: impl Fn() -> Result<(u128, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_U128_u64_String(mut f: impl FnMut() -> Result<Result<(u128, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_U128_u64_String(f: impl FnOnce() -> Result<u64, Result<(u128, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_U128_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(u128, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_U128_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_U128_u64_String(mut f: Box<dyn FnMut() -> Result<(u128, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_U128_u64_String(x: Result<(u128, u64), String>, n: u64) -> String { assert_eq!(n, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_U128_u64_String(x: Result<(u128, u64), String>, need: u64) -> String { assert_eq!(need, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_U128_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_U128_u64_String = std::collections::VecDeque<Result<(u128, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_U128_u64(seed: u64, pattern: u64, f: impl FnOnce(([u128; 2], u64)) -> ([u128; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_U128_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_U128_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_U128_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<u128>, u64)) -> (Vec<u128>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_U128_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_U128_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_U128_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<u128>, u64)) -> (Box<u128>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_U128_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_U128_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_U128_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<u128>, u64)) -> (std::ops::Bound<u128>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_U128_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_U128_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_U128_String_u64(seed: u64, pattern: u64) -> (Result<u128, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_U128_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_U128_String_u64(seed: u64, pattern: u64) -> (Result<u128, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_U128_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Ip_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::net::IpAddr, u64), String>) -> Result<(std::net::IpAddr, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Ip_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); sh_res_pair_Ip_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Ip_u64_String(x: Result<(std::net::IpAddr, u64), String>, place0: u64) -> String { assert_eq!(place0, 4242); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Ip_u64_String(x: &mut Result<(std::net::IpAddr, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Ip_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Ip_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::net::IpAddr, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Ip_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Ip_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::net::IpAddr, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Ip_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Ip_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::net::IpAddr, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Ip_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Ip_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::net::IpAddr, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Ip_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Ip_u64_String(f: impl Fn() -> Result<(std::net::IpAddr, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Ip_u64_String(mut f: impl FnMut() -> Result<Result<(std::net::IpAddr, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Ip_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::net::IpAddr, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Ip_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::net::IpAddr, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Ip_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Ip_u64_String(mut f: Box<dyn FnMut() -> Result<(std::net::IpAddr, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Ip_u64_String(x: Result<(std::net::IpAddr, u64), String>, state: u64) -> String { assert_eq!(state, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Ip_u64_String(x: Result<(std::net::IpAddr, u64), String>, status: u64) -> String { assert_eq!(status, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Ip_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Ip_u64_String = std::collections::VecDeque<Result<(std::net::IpAddr, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Ip_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::net::IpAddr; 2], u64)) -> ([std::net::IpAddr; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Ip_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Ip_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Ip_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::net::IpAddr>, u64)) -> (Vec<std::net::IpAddr>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Ip_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Ip_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Ip_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::net::IpAddr>, u64)) -> (Box<std::net::IpAddr>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Ip_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Ip_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Ip_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::net::IpAddr>, u64)) -> (std::ops::Bound<std::net::IpAddr>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Ip_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Ip_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Ip_String_u64(seed: u64, pattern: u64) -> (Result<std::net::IpAddr, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Ip_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Ip_String_u64(seed: u64, pattern: u64) -> (Result<std::net::IpAddr, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Ip_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_Whole_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::ops::RangeInclusive<u64>, u64), String>) -> Result<(std::ops::RangeInclusive<u64>, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Whole_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); sh_res_pair_Whole_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_Whole_u64_String(x: Result<(std::ops::RangeInclusive<u64>, u64), String>, word0_0: u64) -> String { assert_eq!(word0_0, 4242); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_Whole_u64_String(x: &mut Result<(std::ops::RangeInclusive<u64>, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_Whole_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_Whole_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::ops::RangeInclusive<u64>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_Whole_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Whole_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::ops::RangeInclusive<u64>, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_Whole_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Whole_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::ops::RangeInclusive<u64>, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Whole_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_Whole_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::ops::RangeInclusive<u64>, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_Whole_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_Whole_u64_String(f: impl Fn() -> Result<(std::ops::RangeInclusive<u64>, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_Whole_u64_String(mut f: impl FnMut() -> Result<Result<(std::ops::RangeInclusive<u64>, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_Whole_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::ops::RangeInclusive<u64>, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_Whole_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::ops::RangeInclusive<u64>, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_Whole_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Whole_u64_String(mut f: Box<dyn FnMut() -> Result<(std::ops::RangeInclusive<u64>, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_Whole_u64_String(x: Result<(std::ops::RangeInclusive<u64>, u64), String>, error: u64) -> String { assert_eq!(error, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_Whole_u64_String(x: Result<(std::ops::RangeInclusive<u64>, u64), String>, given0: u64) -> String { assert_eq!(given0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_Whole_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Whole_u64_String = std::collections::VecDeque<Result<(std::ops::RangeInclusive<u64>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_Whole_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::ops::RangeInclusive<u64>; 2], u64)) -> ([std::ops::RangeInclusive<u64>; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_Whole_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_Whole_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_Whole_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::ops::RangeInclusive<u64>>, u64)) -> (Vec<std::ops::RangeInclusive<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_Whole_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_Whole_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_Whole_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::ops::RangeInclusive<u64>>, u64)) -> (Box<std::ops::RangeInclusive<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_Whole_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_Whole_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_Whole_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::ops::RangeInclusive<u64>>, u64)) -> (std::ops::Bound<std::ops::RangeInclusive<u64>>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_Whole_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_Whole_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_Whole_String_u64(seed: u64, pattern: u64) -> (Result<std::ops::RangeInclusive<u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Whole_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Whole_String_u64(seed: u64, pattern: u64) -> (Result<std::ops::RangeInclusive<u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Whole_String_u64(s) }

#[blood::visible]
pub fn kept_changed_res_pair_OsPath_u64_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Result<(std::path::PathBuf, u64), String>) -> Result<(std::path::PathBuf, u64), String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_OsPath_u64_String(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); sh_res_pair_OsPath_u64_String(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_pair_OsPath_u64_String(x: Result<(std::path::PathBuf, u64), String>, len: u64) -> String { assert_eq!(len, 4242); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn change_res_pair_OsPath_u64_String(x: &mut Result<(std::path::PathBuf, u64), String>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_res_pair_OsPath_u64_String(s)); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(old, &mut o); o.text }

#[blood::visible]
pub fn fallible_res_pair_OsPath_u64_String(seed: u64, pattern: u64) -> Result<Result<(std::path::PathBuf, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_pair_OsPath_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_OsPath_u64_String(seed: u64, pattern: u64) -> Result<u64, Result<(std::path::PathBuf, u64), String>> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_res_pair_OsPath_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_OsPath_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(Result<(std::path::PathBuf, u64), String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_OsPath_u64_String(s)) }

#[blood::visible]
pub fn arg_changed_res_pair_OsPath_u64_String(seed: u64, pattern: u64, mut f: impl FnMut(&mut Result<(std::path::PathBuf, u64), String>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_res_pair_OsPath_u64_String(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_res_pair_OsPath_u64_String(f: impl Fn() -> Result<(std::path::PathBuf, u64), String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_pair_OsPath_u64_String(mut f: impl FnMut() -> Result<Result<(std::path::PathBuf, u64), String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_res_pair_OsPath_u64_String(f: impl FnOnce() -> Result<u64, Result<(std::path::PathBuf, u64), String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_pair_OsPath_u64_String(seed: u64, pattern: u64, f: Box<dyn Fn(Result<(std::path::PathBuf, u64), String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_pair_OsPath_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_OsPath_u64_String(mut f: Box<dyn FnMut() -> Result<(std::path::PathBuf, u64), String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_pair_OsPath_u64_String(x: Result<(std::path::PathBuf, u64), String>, place: u64) -> String { assert_eq!(place, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_pair_OsPath_u64_String(x: Result<(std::path::PathBuf, u64), String>, place0: u64) -> String { assert_eq!(place0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_OsPath_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_OsPath_u64_String = std::collections::VecDeque<Result<(std::path::PathBuf, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_OsPath_u64(seed: u64, pattern: u64, f: impl FnOnce(([std::path::PathBuf; 2], u64)) -> ([std::path::PathBuf; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_OsPath_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_OsPath_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_OsPath_u64(seed: u64, pattern: u64, f: impl FnOnce((Vec<std::path::PathBuf>, u64)) -> (Vec<std::path::PathBuf>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_OsPath_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_OsPath_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_OsPath_u64(seed: u64, pattern: u64, f: impl FnOnce((Box<std::path::PathBuf>, u64)) -> (Box<std::path::PathBuf>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_OsPath_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_OsPath_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_bnd_OsPath_u64(seed: u64, pattern: u64, f: impl FnOnce((std::ops::Bound<std::path::PathBuf>, u64)) -> (std::ops::Bound<std::path::PathBuf>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bnd_OsPath_u64(s)); let mut o = Out::<()>::new(); sh_pair_bnd_OsPath_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_res_OsPath_String_u64(seed: u64, pattern: u64) -> (Result<std::path::PathBuf, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_OsPath_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_OsPath_String_u64(seed: u64, pattern: u64) -> (Result<std::path::PathBuf, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_OsPath_String_u64(s) }

#[blood::visible]
pub async fn param_started_res_pair_PathCow_u64_String(x: Result<(std::borrow::Cow<'static, std::path::Path>, u64), String>, word0_0: u64) -> String { assert_eq!(word0_0, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_PathCow_u64_String(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_PathCow_u64_String = std::collections::VecDeque<Result<(std::borrow::Cow<'static, std::path::Path>, u64), String>>;

#[blood::visible]
pub async fn awaited_pair_res_PathCow_String_u64(seed: u64, pattern: u64) -> (Result<std::borrow::Cow<'static, std::path::Path>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_PathCow_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_PathCow_String_u64(seed: u64, pattern: u64) -> (Result<std::borrow::Cow<'static, std::path::Path>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_PathCow_String_u64(s) }

#[blood::visible]
pub fn fallible_res_pair_T_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<Result<(T, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_res_pair_T_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_T_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<u64, Result<(T, u64), String>> { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Err(mk_res_pair_T_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_T_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(Result<(T, u64), String>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_T_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_T_u64_String<T>(f: impl Fn() -> Result<(T, u64), String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_res_pair_T_u64_String<T>(mut f: impl FnMut() -> Result<Result<(T, u64), String>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_res_pair_T_u64_String<T>(f: impl FnOnce() -> Result<u64, Result<(T, u64), String>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_res_pair_T_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(T, u64), String>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_T_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_T_u64_String<T: Send + 'static>(mut f: Box<dyn FnMut() -> Result<(T, u64), String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_res_pair_T_u64_String<T>(x: Result<(T, u64), String>, key: u64) -> (String, Vec<T>) { assert_eq!(key, 4242); turn().await; let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_res_pair_T_u64_String<T: Send + 'static>(x: Result<(T, u64), String>, len: u64) -> (String, Vec<T>) { assert_eq!(len, 4242); turn().await; let mut o = Out::new(); sh_res_pair_T_u64_String(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_T_u64_String<T> = std::collections::VecDeque<Result<(T, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_T_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce(([T; 2], u64)) -> ([T; 2], u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_arr_T_u64(s)); let mut o = Out::new(); sh_pair_arr_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_box_T_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Box<T>, u64)) -> (Box<T>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_box_T_u64(s)); let mut o = Out::new(); sh_pair_box_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_bnd_T_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((std::ops::Bound<T>, u64)) -> (std::ops::Bound<T>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_bnd_T_u64(s)); let mut o = Out::new(); sh_pair_bnd_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_res_T_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<T, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_T_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_T_String_u64<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<T, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_T_String_u64(s) }

#[blood::visible]
pub fn fallible_res_pair_VecT_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<Result<(Vec<T>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_res_pair_VecT_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_VecT_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<u64, Result<(Vec<T>, u64), String>> { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Err(mk_res_pair_VecT_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_VecT_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(Result<(Vec<T>, u64), String>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_VecT_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_VecT_u64_String<T>(f: impl Fn() -> Result<(Vec<T>, u64), String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_res_pair_VecT_u64_String<T>(mut f: impl FnMut() -> Result<Result<(Vec<T>, u64), String>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_res_pair_VecT_u64_String<T>(f: impl FnOnce() -> Result<u64, Result<(Vec<T>, u64), String>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_res_pair_VecT_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(Vec<T>, u64), String>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_VecT_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_VecT_u64_String<T: Send + 'static>(mut f: Box<dyn FnMut() -> Result<(Vec<T>, u64), String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_res_pair_VecT_u64_String<T>(x: Result<(Vec<T>, u64), String>, size: u64) -> (String, Vec<T>) { assert_eq!(size, 4242); turn().await; let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_res_pair_VecT_u64_String<T: Send + 'static>(x: Result<(Vec<T>, u64), String>, sizes: u64) -> (String, Vec<T>) { assert_eq!(sizes, 4242); turn().await; let mut o = Out::new(); sh_res_pair_VecT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_VecT_u64_String<T> = std::collections::VecDeque<Result<(Vec<T>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_VecT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce(([Vec<T>; 2], u64)) -> ([Vec<T>; 2], u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_arr_VecT_u64(s)); let mut o = Out::new(); sh_pair_arr_VecT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_vec_VecT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Vec<Vec<T>>, u64)) -> (Vec<Vec<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_vec_VecT_u64(s)); let mut o = Out::new(); sh_pair_vec_VecT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_box_VecT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Box<Vec<T>>, u64)) -> (Box<Vec<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_box_VecT_u64(s)); let mut o = Out::new(); sh_pair_box_VecT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_bnd_VecT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((std::ops::Bound<Vec<T>>, u64)) -> (std::ops::Bound<Vec<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_bnd_VecT_u64(s)); let mut o = Out::new(); sh_pair_bnd_VecT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_res_VecT_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Vec<T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_VecT_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_VecT_String_u64<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Vec<T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_VecT_String_u64(s) }

#[blood::visible]
pub fn fallible_res_pair_MapT_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<Result<(std::collections::BTreeMap<u64, T>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_res_pair_MapT_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_MapT_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<u64, Result<(std::collections::BTreeMap<u64, T>, u64), String>> { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Err(mk_res_pair_MapT_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_MapT_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(Result<(std::collections::BTreeMap<u64, T>, u64), String>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_MapT_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_MapT_u64_String<T>(f: impl Fn() -> Result<(std::collections::BTreeMap<u64, T>, u64), String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_res_pair_MapT_u64_String<T>(mut f: impl FnMut() -> Result<Result<(std::collections::BTreeMap<u64, T>, u64), String>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_res_pair_MapT_u64_String<T>(f: impl FnOnce() -> Result<u64, Result<(std::collections::BTreeMap<u64, T>, u64), String>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_res_pair_MapT_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(std::collections::BTreeMap<u64, T>, u64), String>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_MapT_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_MapT_u64_String<T: Send + 'static>(mut f: Box<dyn FnMut() -> Result<(std::collections::BTreeMap<u64, T>, u64), String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_res_pair_MapT_u64_String<T>(x: Result<(std::collections::BTreeMap<u64, T>, u64), String>, all: u64) -> (String, Vec<T>) { assert_eq!(all, 4242); turn().await; let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_res_pair_MapT_u64_String<T: Send + 'static>(x: Result<(std::collections::BTreeMap<u64, T>, u64), String>, boxed: u64) -> (String, Vec<T>) { assert_eq!(boxed, 4242); turn().await; let mut o = Out::new(); sh_res_pair_MapT_u64_String(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_MapT_u64_String<T> = std::collections::VecDeque<Result<(std::collections::BTreeMap<u64, T>, u64), String>>;

#[blood::visible]
pub fn both_pair_arr_MapT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce(([std::collections::BTreeMap<u64, T>; 2], u64)) -> ([std::collections::BTreeMap<u64, T>; 2], u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_arr_MapT_u64(s)); let mut o = Out::new(); sh_pair_arr_MapT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_vec_MapT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Vec<std::collections::BTreeMap<u64, T>>, u64)) -> (Vec<std::collections::BTreeMap<u64, T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_vec_MapT_u64(s)); let mut o = Out::new(); sh_pair_vec_MapT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_box_MapT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Box<std::collections::BTreeMap<u64, T>>, u64)) -> (Box<std::collections::BTreeMap<u64, T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_box_MapT_u64(s)); let mut o = Out::new(); sh_pair_box_MapT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_bnd_MapT_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((std::ops::Bound<std::collections::BTreeMap<u64, T>>, u64)) -> (std::ops::Bound<std::collections::BTreeMap<u64, T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_bnd_MapT_u64(s)); let mut o = Out::new(); sh_pair_bnd_MapT_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_res_MapT_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<std::collections::BTreeMap<u64, T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_MapT_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_MapT_String_u64<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<std::collections::BTreeMap<u64, T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_MapT_String_u64(s) }

#[blood::visible]
pub fn error_res_pair_Shelf_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<u64, Result<(Shelf<T>, u64), String>> { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Err(mk_res_pair_Shelf_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Shelf_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(Result<(Shelf<T>, u64), String>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_Shelf_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_Shelf_u64_String<T>(f: impl Fn() -> Result<(Shelf<T>, u64), String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_res_pair_Shelf_u64_String<T>(mut f: impl FnMut() -> Result<Result<(Shelf<T>, u64), String>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_res_pair_Shelf_u64_String<T>(f: impl FnOnce() -> Result<u64, Result<(Shelf<T>, u64), String>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_res_pair_Shelf_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(Shelf<T>, u64), String>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_Shelf_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Shelf_u64_String<T: Send + 'static>(mut f: Box<dyn FnMut() -> Result<(Shelf<T>, u64), String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_res_pair_Shelf_u64_String<T>(x: Result<(Shelf<T>, u64), String>, out: u64) -> (String, Vec<T>) { assert_eq!(out, 4242); turn().await; let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_res_pair_Shelf_u64_String<T: Send + 'static>(x: Result<(Shelf<T>, u64), String>, owner: u64) -> (String, Vec<T>) { assert_eq!(owner, 4242); turn().await; let mut o = Out::new(); sh_res_pair_Shelf_u64_String(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Shelf_u64_String<T> = std::collections::VecDeque<Result<(Shelf<T>, u64), String>>;

#[blood::visible]
pub fn both_pair_vec_Shelf_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Vec<Shelf<T>>, u64)) -> (Vec<Shelf<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_vec_Shelf_u64(s)); let mut o = Out::new(); sh_pair_vec_Shelf_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_box_Shelf_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Box<Shelf<T>>, u64)) -> (Box<Shelf<T>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_box_Shelf_u64(s)); let mut o = Out::new(); sh_pair_box_Shelf_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_res_Shelf_String_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Shelf<T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_Shelf_String_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Shelf_String_u64<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Shelf<T>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_Shelf_String_u64(s) }

#[blood::visible]
pub fn fallible_res_pair_Roll_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<Result<(Box<Row<T>>, u64), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_res_pair_Roll_u64_String(s)) }

#[blood::visible]
pub fn error_res_pair_Roll_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<u64, Result<(Box<Row<T>>, u64), String>> { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Err(mk_res_pair_Roll_u64_String(s)) }

#[blood::visible]
pub fn arg_res_pair_Roll_u64_String<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(Result<(Box<Row<T>>, u64), String>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_Roll_u64_String(s)) }

#[blood::visible]
pub fn answer_res_pair_Roll_u64_String<T>(f: impl Fn() -> Result<(Box<Row<T>>, u64), String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_res_pair_Roll_u64_String<T>(mut f: impl FnMut() -> Result<Result<(Box<Row<T>>, u64), String>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_res_pair_Roll_u64_String<T>(f: impl FnOnce() -> Result<u64, Result<(Box<Row<T>>, u64), String>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_res_pair_Roll_u64_String<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn(Result<(Box<Row<T>>, u64), String>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_res_pair_Roll_u64_String(s)) }

#[blood::visible]
pub fn kept_answer_res_pair_Roll_u64_String<T: Send + 'static>(mut f: Box<dyn FnMut() -> Result<(Box<Row<T>>, u64), String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_res_pair_Roll_u64_String<T>(x: Result<(Box<Row<T>>, u64), String>, this: u64) -> (String, Vec<T>) { assert_eq!(this, 4242); turn().await; let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_res_pair_Roll_u64_String<T: Send + 'static>(x: Result<(Box<Row<T>>, u64), String>, to: u64) -> (String, Vec<T>) { assert_eq!(to, 4242); turn().await; let mut o = Out::new(); sh_res_pair_Roll_u64_String(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_pair_Roll_u64_String<T> = std::collections::VecDeque<Result<(Box<Row<T>>, u64), String>>;

#[blood::visible]
pub fn both_pair_vec_Roll_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Vec<Box<Row<T>>>, u64)) -> (Vec<Box<Row<T>>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_vec_Roll_u64(s)); let mut o = Out::new(); sh_pair_vec_Roll_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn both_pair_box_Roll_u64<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Box<Box<Row<T>>>, u64)) -> (Box<Box<Row<T>>>, u64)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_box_Roll_u64(s)); let mut o = Out::new(); sh_pair_box_Roll_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn started_pair_res_Roll_String_u64<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Result<Box<Row<T>>, String>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_res_Roll_String_u64(s) }

#[blood::visible]
pub fn result_opt_pair_u64_Steps(seed: u64, pattern: u64) -> Option<(u64, impl Iterator<Item = u64>)> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_pair_u64_Steps(s) }

#[blood::visible]
pub fn result_pair_arr_Steps_u64(seed: u64, pattern: u64) -> ([impl Iterator<Item = u64>; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_Steps_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Steps_String_u64(seed: u64, pattern: u64) -> (Result<impl Iterator<Item = u64>, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Steps_String_u64(s) }

#[blood::visible]
pub fn result_opt_pair_u64_Call(seed: u64, pattern: u64) -> Option<(u64, impl Fn(u64) -> u64)> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_pair_u64_Call(s) }

#[blood::visible]
pub fn result_pair_arr_Call_u64(seed: u64, pattern: u64) -> ([impl Fn(u64) -> u64; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_Call_u64(s) }

#[blood::visible]
pub async fn started_pair_res_Call_String_u64(seed: u64, pattern: u64) -> (Result<impl Fn(u64) -> u64, String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Call_String_u64(s) }

#[blood::visible]
pub fn arg_pair_opt_str_u64(seed: u64, pattern: u64, f: impl FnOnce((Option<&str>, u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_opt_str_u64(s)) }

#[blood::visible]
pub fn result_opt_res_str_String<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Option<Result<&'a str, String>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_str_String(s) }

#[blood::visible]
pub async fn awaited_pair_opt_SliceU64_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Option<&'a [u64]>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_SliceU64_u64(s) }

#[blood::visible]
pub async fn started_pair_opt_SliceU64_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Option<&'a [u64]>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_SliceU64_u64(s) }

#[blood::visible]
pub fn result_pair_vec_SliceU64_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Vec<&'a [u64]>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_vec_SliceU64_u64(s) }

#[blood::visible]
pub fn kept_arg_pair_opt_Spans_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((Option<&[std::ops::Range<u64>]>, u64)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_opt_Spans_u64(s)) }

#[blood::visible]
pub async fn started_pair_res_Spans_String_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Result<&'a [std::ops::Range<u64>], String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_res_Spans_String_u64(s) }

#[blood::visible]
pub fn error_pair_opt_RefT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<u64, (Option<&'a T>, u64)> { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Err(mk_pair_opt_RefT_u64(s)) }

#[blood::visible]
pub fn arg_pair_opt_RefT_u64<T>(seed: u64, pattern: u64, shelf: &Shelf<T>, mut f: impl FnMut((Option<&T>, u64)) -> String) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_pair_opt_RefT_u64(s)) }

#[blood::visible]
pub fn result_opt_res_RefT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<Result<&'a T, String>> { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_res_RefT_String(s) }

#[blood::visible]
pub fn error_pair_opt_SliceT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<u64, (Option<&'a [T]>, u64)> { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Err(mk_pair_opt_SliceT_u64(s)) }

#[blood::visible]
pub fn kept_arg_pair_opt_SliceT_u64<T: Send + 'static>(seed: u64, pattern: u64, shelf: &Shelf<T>, f: Box<dyn Fn((Option<&[T]>, u64)) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_pair_opt_SliceT_u64(s)) }

#[blood::visible]
pub fn result_opt_res_SliceT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<Result<&'a [T], String>> { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_res_SliceT_String(s) }

#[blood::visible]
pub fn fallible_pair_opt_Strip_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<(Option<&'a Row<T>>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Ok(mk_pair_opt_Strip_u64(s)) }

#[blood::visible]
pub async fn started_pair_opt_Strip_u64<'a, T: Send + 'static + 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> (Option<&'a Row<T>>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_opt_Strip_u64(s) }

#[blood::visible]
pub fn result_opt_res_Strip_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<Result<&'a Row<T>, String>> { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_res_Strip_String(s) }

#[blood::visible]
pub fn fallible_pair_opt_RefObj_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<(Option<&'a Obj>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_opt_RefObj_u64(s)) }

#[blood::visible]
pub fn error_pair_opt_RefObj_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Result<u64, (Option<&'a Obj>, u64)> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_pair_opt_RefObj_u64(s)) }

#[blood::visible]
pub fn arg_pair_opt_RefObj_u64(seed: u64, pattern: u64, mut f: impl FnMut((Option<&Obj>, u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_opt_RefObj_u64(s)) }

#[blood::visible]
pub async fn awaited_pair_opt_RefObj_u64<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (Option<&'a Obj>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_RefObj_u64(s) }

#[blood::visible]
pub fn result_opt_res_RefObj_String<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Option<Result<&'a Obj, String>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_RefObj_String(s) }

#[blood::visible]
pub fn error_pair_opt_MutT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Result<u64, (Option<&'a mut T>, u64)> { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; Err(mk_pair_opt_MutT_u64(s)) }

#[blood::visible]
pub async fn awaited_pair_opt_MutT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> (Option<&'a mut T>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_opt_MutT_u64(s) }

#[blood::visible]
pub async fn started_pair_opt_MutT_u64<'a, T: Send + 'static + 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> (Option<&'a mut T>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_opt_MutT_u64(s) }

#[blood::visible]
pub fn result_pair_arr_MutT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> ([&'a mut T; 2], u64) { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_arr_MutT_u64(s) }

#[blood::visible]
pub fn result_opt_res_MutT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Option<Result<&'a mut T, String>> { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_opt_res_MutT_String(s) }

#[blood::visible]
pub fn error_pair_opt_MutObj_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Result<u64, (Option<&'a mut Obj>, u64)> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_pair_opt_MutObj_u64(s)) }

#[blood::visible]
pub fn kept_arg_pair_opt_MutObj_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((Option<&mut Obj>, u64)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_opt_MutObj_u64(s)) }

#[blood::visible]
pub async fn awaited_pair_opt_MutObj_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> (Option<&'a mut Obj>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_MutObj_u64(s) }

#[blood::visible]
pub async fn started_pair_opt_MutObj_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> (Option<&'a mut Obj>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_MutObj_u64(s) }

#[blood::visible]
pub fn result_pair_arr_MutObj_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> ([&'a mut Obj; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_MutObj_u64(s) }

#[blood::visible]
pub fn result_opt_res_MutObj_String<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Option<Result<&'a mut Obj, String>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_MutObj_String(s) }

#[blood::visible]
pub async fn awaited_pair_opt_MutsT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> (Option<&'a mut [T]>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_opt_MutsT_u64(s) }

#[blood::visible]
pub async fn started_pair_opt_MutsT_u64<'a, T: Send + 'static + 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> (Option<&'a mut [T]>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_opt_MutsT_u64(s) }

#[blood::visible]
pub fn result_pair_arr_MutsT_u64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> ([&'a mut [T]; 2], u64) { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_pair_arr_MutsT_u64(s) }

#[blood::visible]
pub fn result_opt_res_MutsT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Option<Result<&'a mut [T], String>> { let s = &mut Src::new(seed, pattern); s.changed = &mut shelf.0; mk_opt_res_MutsT_String(s) }

#[blood::visible]
pub async fn awaited_pair_opt_MutsU64_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> (Option<&'a mut [u64]>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_MutsU64_u64(s) }

#[blood::visible]
pub async fn started_pair_opt_MutsU64_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> (Option<&'a mut [u64]>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_MutsU64_u64(s) }

#[blood::visible]
pub fn result_pair_arr_MutsU64_u64<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> ([&'a mut [u64]; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_MutsU64_u64(s) }

#[blood::visible]
pub fn result_opt_res_MutsU64_String<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Option<Result<&'a mut [u64], String>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_MutsU64_String(s) }
