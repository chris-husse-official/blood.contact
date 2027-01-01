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

/// Its fields are its own, and it is `Copy`.
#[blood::visible]
#[derive(Clone, Copy)]
pub struct Copied { a: u64, b: u8 }

impl Copied {
    pub fn new(n: u64) -> Copied { Copied { a: n, b: 7 } }
    pub fn number(&self) -> u64 { self.a * 10 + self.b as u64 }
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
struct Src<'a, T> { n: u64, k: u64, t: usize, pattern: u64, values: Vec<Option<T>>, lent: &'a [T], changed: Vec<Option<&'a mut T>> }

impl<'a, T> Src<'a, T> {
    fn new(seed: u64, pattern: u64) -> Self { Src { n: seed, k: 0, t: 0, pattern, values: vec![], lent: &[], changed: vec![] } }
    fn next(&mut self) -> u64 { self.n += 1; self.n }
    fn some(&mut self) -> bool { self.k += 1; match self.pattern { 0 => true, 1 => false, _ => self.k % 2 == 1 } }
    fn count(&mut self) -> usize { match self.pattern { 0 => 2, 1 => 0, _ => 1 } }
    fn value(&mut self) -> T { self.t += 1; self.values[self.t - 1].take().unwrap() }
    fn lent(&mut self) -> &'a T { self.t += 1; &self.lent[self.t - 1] }
    fn lent_all(&mut self) -> &'a [T] { let count = self.count(); self.t += count; &self.lent[self.t - count..self.t] }
    fn changed(&mut self) -> &'a mut T { self.t += 1; self.changed[self.t - 1].take().unwrap() }
}

/// What one side has seen. A value of a type parameter is a `T` in the text.
struct Out<T> { text: String, values: Vec<T> }

impl<T> Out<T> {
    fn new() -> Self { Out { text: String::new(), values: vec![] } }
    fn say(&mut self, what: impl std::fmt::Display) { self.text += &format!("{what};"); }
}

fn mk_pair_u64_u64<T>(s: &mut Src<'_, T>) -> (u64, u64) { (mk_u64(s), mk_u64(s)) }
fn sh_pair_u64_u64<T>(x: (u64, u64), o: &mut Out<T>) { sh_u64(x.0, o); sh_u64(x.1, o); }
fn mk_u64<T>(s: &mut Src<'_, T>) -> u64 { s.next() }
fn sh_u64<T>(x: u64, o: &mut Out<T>) { o.say(x); }
fn mk_res_u64_String<T>(s: &mut Src<'_, T>) -> Result<u64, String> { if s.some() { Ok(mk_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_u64_String<T>(x: Result<u64, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_String<T>(s: &mut Src<'_, T>) -> String { long(s.next()) }
fn sh_String<T>(x: String, o: &mut Out<T>) { o.say(x); }
fn mk_pair_bool_u64<T>(s: &mut Src<'_, T>) -> (bool, u64) { (mk_bool(s), mk_u64(s)) }
fn sh_pair_bool_u64<T>(x: (bool, u64), o: &mut Out<T>) { sh_bool(x.0, o); sh_u64(x.1, o); }
fn mk_bool<T>(s: &mut Src<'_, T>) -> bool { s.next() % 2 == 0 }
fn sh_bool<T>(x: bool, o: &mut Out<T>) { o.say(x); }
fn mk_pair_u64_bool<T>(s: &mut Src<'_, T>) -> (u64, bool) { (mk_u64(s), mk_bool(s)) }
fn sh_pair_u64_bool<T>(x: (u64, bool), o: &mut Out<T>) { sh_u64(x.0, o); sh_bool(x.1, o); }
fn mk_res_bool_String<T>(s: &mut Src<'_, T>) -> Result<bool, String> { if s.some() { Ok(mk_bool(s)) } else { Err(mk_String(s)) } }
fn sh_res_bool_String<T>(x: Result<bool, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_bool(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_char_u64<T>(s: &mut Src<'_, T>) -> (char, u64) { (mk_char(s), mk_u64(s)) }
fn sh_pair_char_u64<T>(x: (char, u64), o: &mut Out<T>) { sh_char(x.0, o); sh_u64(x.1, o); }
fn mk_char<T>(s: &mut Src<'_, T>) -> char { char::from_u32(960 + s.next() as u32 % 100).unwrap() }
fn sh_char<T>(x: char, o: &mut Out<T>) { o.say(x as u32); }
fn mk_pair_u64_char<T>(s: &mut Src<'_, T>) -> (u64, char) { (mk_u64(s), mk_char(s)) }
fn sh_pair_u64_char<T>(x: (u64, char), o: &mut Out<T>) { sh_u64(x.0, o); sh_char(x.1, o); }
fn mk_res_char_String<T>(s: &mut Src<'_, T>) -> Result<char, String> { if s.some() { Ok(mk_char(s)) } else { Err(mk_String(s)) } }
fn sh_res_char_String<T>(x: Result<char, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_char(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_f64_u64<T>(s: &mut Src<'_, T>) -> (f64, u64) { (mk_f64(s), mk_u64(s)) }
fn sh_pair_f64_u64<T>(x: (f64, u64), o: &mut Out<T>) { sh_f64(x.0, o); sh_u64(x.1, o); }
fn mk_f64<T>(s: &mut Src<'_, T>) -> f64 { s.next() as f64 + 0.5 }
fn sh_f64<T>(x: f64, o: &mut Out<T>) { o.say(x.to_bits()); }
fn mk_pair_u64_f64<T>(s: &mut Src<'_, T>) -> (u64, f64) { (mk_u64(s), mk_f64(s)) }
fn sh_pair_u64_f64<T>(x: (u64, f64), o: &mut Out<T>) { sh_u64(x.0, o); sh_f64(x.1, o); }
fn mk_res_f64_String<T>(s: &mut Src<'_, T>) -> Result<f64, String> { if s.some() { Ok(mk_f64(s)) } else { Err(mk_String(s)) } }
fn sh_res_f64_String<T>(x: Result<f64, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_f64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_unit_u64<T>(s: &mut Src<'_, T>) -> ((), u64) { (mk_unit(s), mk_u64(s)) }
fn sh_pair_unit_u64<T>(x: ((), u64), o: &mut Out<T>) { sh_unit(x.0, o); sh_u64(x.1, o); }
fn mk_unit<T>(s: &mut Src<'_, T>) -> () { () }
fn sh_unit<T>(x: (), o: &mut Out<T>) { o.say("unit"); }
fn mk_pair_u64_unit<T>(s: &mut Src<'_, T>) -> (u64, ()) { (mk_u64(s), mk_unit(s)) }
fn sh_pair_u64_unit<T>(x: (u64, ()), o: &mut Out<T>) { sh_u64(x.0, o); sh_unit(x.1, o); }
fn mk_res_unit_String<T>(s: &mut Src<'_, T>) -> Result<(), String> { if s.some() { Ok(mk_unit(s)) } else { Err(mk_String(s)) } }
fn sh_res_unit_String<T>(x: Result<(), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_unit(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Ordering_u64<T>(s: &mut Src<'_, T>) -> (std::cmp::Ordering, u64) { (mk_Ordering(s), mk_u64(s)) }
fn sh_pair_Ordering_u64<T>(x: (std::cmp::Ordering, u64), o: &mut Out<T>) { sh_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_Ordering<T>(s: &mut Src<'_, T>) -> std::cmp::Ordering { [std::cmp::Ordering::Less, std::cmp::Ordering::Equal, std::cmp::Ordering::Greater][s.next() as usize % 3] }
fn sh_Ordering<T>(x: std::cmp::Ordering, o: &mut Out<T>) { o.say(x as i8 + 1); }
fn mk_pair_u64_Ordering<T>(s: &mut Src<'_, T>) -> (u64, std::cmp::Ordering) { (mk_u64(s), mk_Ordering(s)) }
fn sh_pair_u64_Ordering<T>(x: (u64, std::cmp::Ordering), o: &mut Out<T>) { sh_u64(x.0, o); sh_Ordering(x.1, o); }
fn mk_res_Ordering_String<T>(s: &mut Src<'_, T>) -> Result<std::cmp::Ordering, String> { if s.some() { Ok(mk_Ordering(s)) } else { Err(mk_String(s)) } }
fn sh_res_Ordering_String<T>(x: Result<std::cmp::Ordering, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Ordering(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Duration_u64<T>(s: &mut Src<'_, T>) -> (std::time::Duration, u64) { (mk_Duration(s), mk_u64(s)) }
fn sh_pair_Duration_u64<T>(x: (std::time::Duration, u64), o: &mut Out<T>) { sh_Duration(x.0, o); sh_u64(x.1, o); }
fn mk_Duration<T>(s: &mut Src<'_, T>) -> std::time::Duration { std::time::Duration::from_nanos(s.next()) }
fn sh_Duration<T>(x: std::time::Duration, o: &mut Out<T>) { o.say(x.as_nanos()); }
fn mk_pair_u64_Duration<T>(s: &mut Src<'_, T>) -> (u64, std::time::Duration) { (mk_u64(s), mk_Duration(s)) }
fn sh_pair_u64_Duration<T>(x: (u64, std::time::Duration), o: &mut Out<T>) { sh_u64(x.0, o); sh_Duration(x.1, o); }
fn mk_res_Duration_String<T>(s: &mut Src<'_, T>) -> Result<std::time::Duration, String> { if s.some() { Ok(mk_Duration(s)) } else { Err(mk_String(s)) } }
fn sh_res_Duration_String<T>(x: Result<std::time::Duration, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Duration(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_String_u64<T>(s: &mut Src<'_, T>) -> (String, u64) { (mk_String(s), mk_u64(s)) }
fn sh_pair_String_u64<T>(x: (String, u64), o: &mut Out<T>) { sh_String(x.0, o); sh_u64(x.1, o); }
fn mk_pair_u64_String<T>(s: &mut Src<'_, T>) -> (u64, String) { (mk_u64(s), mk_String(s)) }
fn sh_pair_u64_String<T>(x: (u64, String), o: &mut Out<T>) { sh_u64(x.0, o); sh_String(x.1, o); }
fn mk_pair_VecU64_u64<T>(s: &mut Src<'_, T>) -> (Vec<u64>, u64) { (mk_VecU64(s), mk_u64(s)) }
fn sh_pair_VecU64_u64<T>(x: (Vec<u64>, u64), o: &mut Out<T>) { sh_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_VecU64<T>(s: &mut Src<'_, T>) -> Vec<u64> { (0..s.count()).map(|_| s.next()).collect() }
fn sh_VecU64<T>(x: Vec<u64>, o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y); } }
fn mk_pair_u64_VecU64<T>(s: &mut Src<'_, T>) -> (u64, Vec<u64>) { (mk_u64(s), mk_VecU64(s)) }
fn sh_pair_u64_VecU64<T>(x: (u64, Vec<u64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_VecU64(x.1, o); }
fn mk_res_VecU64_String<T>(s: &mut Src<'_, T>) -> Result<Vec<u64>, String> { if s.some() { Ok(mk_VecU64(s)) } else { Err(mk_String(s)) } }
fn sh_res_VecU64_String<T>(x: Result<Vec<u64>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_VecU64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_VecString_u64<T>(s: &mut Src<'_, T>) -> (Vec<String>, u64) { (mk_VecString(s), mk_u64(s)) }
fn sh_pair_VecString_u64<T>(x: (Vec<String>, u64), o: &mut Out<T>) { sh_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_VecString<T>(s: &mut Src<'_, T>) -> Vec<String> { (0..s.count()).map(|_| long(s.next())).collect() }
fn sh_VecString<T>(x: Vec<String>, o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y); } }
fn mk_pair_u64_VecString<T>(s: &mut Src<'_, T>) -> (u64, Vec<String>) { (mk_u64(s), mk_VecString(s)) }
fn sh_pair_u64_VecString<T>(x: (u64, Vec<String>), o: &mut Out<T>) { sh_u64(x.0, o); sh_VecString(x.1, o); }
fn mk_res_VecString_String<T>(s: &mut Src<'_, T>) -> Result<Vec<String>, String> { if s.some() { Ok(mk_VecString(s)) } else { Err(mk_String(s)) } }
fn sh_res_VecString_String<T>(x: Result<Vec<String>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_VecString(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_Plain_String<T>(s: &mut Src<'_, T>) -> Result<Plain, String> { if s.some() { Ok(mk_Plain(s)) } else { Err(mk_String(s)) } }
fn sh_res_Plain_String<T>(x: Result<Plain, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Plain(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_Plain<T>(s: &mut Src<'_, T>) -> Plain { Plain { a: s.next() as u8, b: (s.next() % 2 == 0, s.next()) } }
fn sh_Plain<T>(x: Plain, o: &mut Out<T>) { o.say(x.a); o.say(x.b.0); o.say(x.b.1); }
fn mk_res_Owned_String<T>(s: &mut Src<'_, T>) -> Result<Owned, String> { if s.some() { Ok(mk_Owned(s)) } else { Err(mk_String(s)) } }
fn sh_res_Owned_String<T>(x: Result<Owned, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Owned(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_Owned<T>(s: &mut Src<'_, T>) -> Owned { Owned { name: long(s.next()), n: s.next() } }
fn sh_Owned<T>(x: Owned, o: &mut Out<T>) { o.say(x.name); o.say(x.n); }
fn mk_opt_opt_u64<T>(s: &mut Src<'_, T>) -> Option<Option<u64>> { if s.some() { Some(mk_opt_u64(s)) } else { None } }
fn sh_opt_opt_u64<T>(x: Option<Option<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_u64(y, o) } None => o.say("none") } }
fn mk_opt_u64<T>(s: &mut Src<'_, T>) -> Option<u64> { if s.some() { Some(mk_u64(s)) } else { None } }
fn sh_opt_u64<T>(x: Option<u64>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_u64(y, o) } None => o.say("none") } }
fn mk_arr_opt_u64<T>(s: &mut Src<'_, T>) -> [Option<u64>; 2] { [mk_opt_u64(s), mk_opt_u64(s)] }
fn sh_arr_opt_u64<T>(x: [Option<u64>; 2], o: &mut Out<T>) { for y in x { sh_opt_u64(y, o) } }
fn mk_opt_arr_u64<T>(s: &mut Src<'_, T>) -> Option<[u64; 2]> { if s.some() { Some(mk_arr_u64(s)) } else { None } }
fn sh_opt_arr_u64<T>(x: Option<[u64; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_u64(y, o) } None => o.say("none") } }
fn mk_arr_u64<T>(s: &mut Src<'_, T>) -> [u64; 2] { [mk_u64(s), mk_u64(s)] }
fn sh_arr_u64<T>(x: [u64; 2], o: &mut Out<T>) { for y in x { sh_u64(y, o) } }
fn mk_opt_vec_u64<T>(s: &mut Src<'_, T>) -> Option<Vec<u64>> { if s.some() { Some(mk_vec_u64(s)) } else { None } }
fn sh_opt_vec_u64<T>(x: Option<Vec<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_vec_u64(y, o) } None => o.say("none") } }
fn mk_vec_u64<T>(s: &mut Src<'_, T>) -> Vec<u64> { (0..s.count()).map(|_| mk_u64(s)).collect() }
fn sh_vec_u64<T>(x: Vec<u64>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_u64(y, o) } }
fn mk_opt_box_u64<T>(s: &mut Src<'_, T>) -> Option<Box<u64>> { if s.some() { Some(mk_box_u64(s)) } else { None } }
fn sh_opt_box_u64<T>(x: Option<Box<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_box_u64(y, o) } None => o.say("none") } }
fn mk_box_u64<T>(s: &mut Src<'_, T>) -> Box<u64> { Box::new(mk_u64(s)) }
fn sh_box_u64<T>(x: Box<u64>, o: &mut Out<T>) { sh_u64(*x, o); }
fn mk_opt_res_u64_String<T>(s: &mut Src<'_, T>) -> Option<Result<u64, String>> { if s.some() { Some(mk_res_u64_String(s)) } else { None } }
fn sh_opt_res_u64_String<T>(x: Option<Result<u64, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_u64_String(y, o) } None => o.say("none") } }
fn mk_arr_res_u64_String<T>(s: &mut Src<'_, T>) -> [Result<u64, String>; 2] { [mk_res_u64_String(s), mk_res_u64_String(s)] }
fn sh_arr_res_u64_String<T>(x: [Result<u64, String>; 2], o: &mut Out<T>) { for y in x { sh_res_u64_String(y, o) } }
fn mk_vec_res_u64_String<T>(s: &mut Src<'_, T>) -> Vec<Result<u64, String>> { (0..s.count()).map(|_| mk_res_u64_String(s)).collect() }
fn sh_vec_res_u64_String<T>(x: Vec<Result<u64, String>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_res_u64_String(y, o) } }
fn mk_opt_opt_bool<T>(s: &mut Src<'_, T>) -> Option<Option<bool>> { if s.some() { Some(mk_opt_bool(s)) } else { None } }
fn sh_opt_opt_bool<T>(x: Option<Option<bool>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_bool(y, o) } None => o.say("none") } }
fn mk_opt_bool<T>(s: &mut Src<'_, T>) -> Option<bool> { if s.some() { Some(mk_bool(s)) } else { None } }
fn sh_opt_bool<T>(x: Option<bool>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_bool(y, o) } None => o.say("none") } }
fn mk_pair_opt_bool_u64<T>(s: &mut Src<'_, T>) -> (Option<bool>, u64) { (mk_opt_bool(s), mk_u64(s)) }
fn sh_pair_opt_bool_u64<T>(x: (Option<bool>, u64), o: &mut Out<T>) { sh_opt_bool(x.0, o); sh_u64(x.1, o); }
fn mk_pair_u64_opt_bool<T>(s: &mut Src<'_, T>) -> (u64, Option<bool>) { (mk_u64(s), mk_opt_bool(s)) }
fn sh_pair_u64_opt_bool<T>(x: (u64, Option<bool>), o: &mut Out<T>) { sh_u64(x.0, o); sh_opt_bool(x.1, o); }
fn mk_arr_opt_bool<T>(s: &mut Src<'_, T>) -> [Option<bool>; 2] { [mk_opt_bool(s), mk_opt_bool(s)] }
fn sh_arr_opt_bool<T>(x: [Option<bool>; 2], o: &mut Out<T>) { for y in x { sh_opt_bool(y, o) } }
fn mk_arr_pair_bool_u64<T>(s: &mut Src<'_, T>) -> [(bool, u64); 2] { [mk_pair_bool_u64(s), mk_pair_bool_u64(s)] }
fn sh_arr_pair_bool_u64<T>(x: [(bool, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_bool_u64(y, o) } }
fn mk_opt_arr_bool<T>(s: &mut Src<'_, T>) -> Option<[bool; 2]> { if s.some() { Some(mk_arr_bool(s)) } else { None } }
fn sh_opt_arr_bool<T>(x: Option<[bool; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_bool(y, o) } None => o.say("none") } }
fn mk_arr_bool<T>(s: &mut Src<'_, T>) -> [bool; 2] { [mk_bool(s), mk_bool(s)] }
fn sh_arr_bool<T>(x: [bool; 2], o: &mut Out<T>) { for y in x { sh_bool(y, o) } }
fn mk_pair_vec_bool_u64<T>(s: &mut Src<'_, T>) -> (Vec<bool>, u64) { (mk_vec_bool(s), mk_u64(s)) }
fn sh_pair_vec_bool_u64<T>(x: (Vec<bool>, u64), o: &mut Out<T>) { sh_vec_bool(x.0, o); sh_u64(x.1, o); }
fn mk_vec_bool<T>(s: &mut Src<'_, T>) -> Vec<bool> { (0..s.count()).map(|_| mk_bool(s)).collect() }
fn sh_vec_bool<T>(x: Vec<bool>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_bool(y, o) } }
fn mk_arr_box_bool<T>(s: &mut Src<'_, T>) -> [Box<bool>; 2] { [mk_box_bool(s), mk_box_bool(s)] }
fn sh_arr_box_bool<T>(x: [Box<bool>; 2], o: &mut Out<T>) { for y in x { sh_box_bool(y, o) } }
fn mk_box_bool<T>(s: &mut Src<'_, T>) -> Box<bool> { Box::new(mk_bool(s)) }
fn sh_box_bool<T>(x: Box<bool>, o: &mut Out<T>) { sh_bool(*x, o); }
fn mk_arr_opt_char<T>(s: &mut Src<'_, T>) -> [Option<char>; 2] { [mk_opt_char(s), mk_opt_char(s)] }
fn sh_arr_opt_char<T>(x: [Option<char>; 2], o: &mut Out<T>) { for y in x { sh_opt_char(y, o) } }
fn mk_opt_char<T>(s: &mut Src<'_, T>) -> Option<char> { if s.some() { Some(mk_char(s)) } else { None } }
fn sh_opt_char<T>(x: Option<char>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_char(y, o) } None => o.say("none") } }
fn mk_opt_arr_char<T>(s: &mut Src<'_, T>) -> Option<[char; 2]> { if s.some() { Some(mk_arr_char(s)) } else { None } }
fn sh_opt_arr_char<T>(x: Option<[char; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_char(y, o) } None => o.say("none") } }
fn mk_arr_char<T>(s: &mut Src<'_, T>) -> [char; 2] { [mk_char(s), mk_char(s)] }
fn sh_arr_char<T>(x: [char; 2], o: &mut Out<T>) { for y in x { sh_char(y, o) } }
fn mk_pair_u64_vec_char<T>(s: &mut Src<'_, T>) -> (u64, Vec<char>) { (mk_u64(s), mk_vec_char(s)) }
fn sh_pair_u64_vec_char<T>(x: (u64, Vec<char>), o: &mut Out<T>) { sh_u64(x.0, o); sh_vec_char(x.1, o); }
fn mk_vec_char<T>(s: &mut Src<'_, T>) -> Vec<char> { (0..s.count()).map(|_| mk_char(s)).collect() }
fn sh_vec_char<T>(x: Vec<char>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_char(y, o) } }
fn mk_box_vec_char<T>(s: &mut Src<'_, T>) -> Box<Vec<char>> { Box::new(mk_vec_char(s)) }
fn sh_box_vec_char<T>(x: Box<Vec<char>>, o: &mut Out<T>) { sh_vec_char(*x, o); }
fn mk_res_vec_char_String<T>(s: &mut Src<'_, T>) -> Result<Vec<char>, String> { if s.some() { Ok(mk_vec_char(s)) } else { Err(mk_String(s)) } }
fn sh_res_vec_char_String<T>(x: Result<Vec<char>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_vec_char(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_box_char_u64<T>(s: &mut Src<'_, T>) -> (Box<char>, u64) { (mk_box_char(s), mk_u64(s)) }
fn sh_pair_box_char_u64<T>(x: (Box<char>, u64), o: &mut Out<T>) { sh_box_char(x.0, o); sh_u64(x.1, o); }
fn mk_box_char<T>(s: &mut Src<'_, T>) -> Box<char> { Box::new(mk_char(s)) }
fn sh_box_char<T>(x: Box<char>, o: &mut Out<T>) { sh_char(*x, o); }
fn mk_vec_box_char<T>(s: &mut Src<'_, T>) -> Vec<Box<char>> { (0..s.count()).map(|_| mk_box_char(s)).collect() }
fn sh_vec_box_char<T>(x: Vec<Box<char>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_box_char(y, o) } }
fn mk_res_box_char_String<T>(s: &mut Src<'_, T>) -> Result<Box<char>, String> { if s.some() { Ok(mk_box_char(s)) } else { Err(mk_String(s)) } }
fn sh_res_box_char_String<T>(x: Result<Box<char>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_box_char(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_arr_opt_f64<T>(s: &mut Src<'_, T>) -> [Option<f64>; 2] { [mk_opt_f64(s), mk_opt_f64(s)] }
fn sh_arr_opt_f64<T>(x: [Option<f64>; 2], o: &mut Out<T>) { for y in x { sh_opt_f64(y, o) } }
fn mk_opt_f64<T>(s: &mut Src<'_, T>) -> Option<f64> { if s.some() { Some(mk_f64(s)) } else { None } }
fn sh_opt_f64<T>(x: Option<f64>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_f64(y, o) } None => o.say("none") } }
fn mk_pair_arr_f64_u64<T>(s: &mut Src<'_, T>) -> ([f64; 2], u64) { (mk_arr_f64(s), mk_u64(s)) }
fn sh_pair_arr_f64_u64<T>(x: ([f64; 2], u64), o: &mut Out<T>) { sh_arr_f64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_f64<T>(s: &mut Src<'_, T>) -> [f64; 2] { [mk_f64(s), mk_f64(s)] }
fn sh_arr_f64<T>(x: [f64; 2], o: &mut Out<T>) { for y in x { sh_f64(y, o) } }
fn mk_arr_vec_f64<T>(s: &mut Src<'_, T>) -> [Vec<f64>; 2] { [mk_vec_f64(s), mk_vec_f64(s)] }
fn sh_arr_vec_f64<T>(x: [Vec<f64>; 2], o: &mut Out<T>) { for y in x { sh_vec_f64(y, o) } }
fn mk_vec_f64<T>(s: &mut Src<'_, T>) -> Vec<f64> { (0..s.count()).map(|_| mk_f64(s)).collect() }
fn sh_vec_f64<T>(x: Vec<f64>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_f64(y, o) } }
fn mk_pair_u64_box_f64<T>(s: &mut Src<'_, T>) -> (u64, Box<f64>) { (mk_u64(s), mk_box_f64(s)) }
fn sh_pair_u64_box_f64<T>(x: (u64, Box<f64>), o: &mut Out<T>) { sh_u64(x.0, o); sh_box_f64(x.1, o); }
fn mk_box_f64<T>(s: &mut Src<'_, T>) -> Box<f64> { Box::new(mk_f64(s)) }
fn sh_box_f64<T>(x: Box<f64>, o: &mut Out<T>) { sh_f64(*x, o); }
fn mk_vec_opt_unit<T>(s: &mut Src<'_, T>) -> Vec<Option<()>> { (0..s.count()).map(|_| mk_opt_unit(s)).collect() }
fn sh_vec_opt_unit<T>(x: Vec<Option<()>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_opt_unit(y, o) } }
fn mk_opt_unit<T>(s: &mut Src<'_, T>) -> Option<()> { if s.some() { Some(mk_unit(s)) } else { None } }
fn sh_opt_unit<T>(x: Option<()>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_unit(y, o) } None => o.say("none") } }
fn mk_pair_u64_arr_unit<T>(s: &mut Src<'_, T>) -> (u64, [(); 2]) { (mk_u64(s), mk_arr_unit(s)) }
fn sh_pair_u64_arr_unit<T>(x: (u64, [(); 2]), o: &mut Out<T>) { sh_u64(x.0, o); sh_arr_unit(x.1, o); }
fn mk_arr_unit<T>(s: &mut Src<'_, T>) -> [(); 2] { [mk_unit(s), mk_unit(s)] }
fn sh_arr_unit<T>(x: [(); 2], o: &mut Out<T>) { for y in x { sh_unit(y, o) } }
fn mk_vec_vec_unit<T>(s: &mut Src<'_, T>) -> Vec<Vec<()>> { (0..s.count()).map(|_| mk_vec_unit(s)).collect() }
fn sh_vec_vec_unit<T>(x: Vec<Vec<()>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_vec_unit(y, o) } }
fn mk_vec_unit<T>(s: &mut Src<'_, T>) -> Vec<()> { (0..s.count()).map(|_| mk_unit(s)).collect() }
fn sh_vec_unit<T>(x: Vec<()>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_unit(y, o) } }
fn mk_vec_box_unit<T>(s: &mut Src<'_, T>) -> Vec<Box<()>> { (0..s.count()).map(|_| mk_box_unit(s)).collect() }
fn sh_vec_box_unit<T>(x: Vec<Box<()>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_box_unit(y, o) } }
fn mk_box_unit<T>(s: &mut Src<'_, T>) -> Box<()> { Box::new(mk_unit(s)) }
fn sh_box_unit<T>(x: Box<()>, o: &mut Out<T>) { sh_unit(*x, o); }
fn mk_arr_arr_Ordering<T>(s: &mut Src<'_, T>) -> [[std::cmp::Ordering; 2]; 2] { [mk_arr_Ordering(s), mk_arr_Ordering(s)] }
fn sh_arr_arr_Ordering<T>(x: [[std::cmp::Ordering; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_Ordering(y, o) } }
fn mk_arr_Ordering<T>(s: &mut Src<'_, T>) -> [std::cmp::Ordering; 2] { [mk_Ordering(s), mk_Ordering(s)] }
fn sh_arr_Ordering<T>(x: [std::cmp::Ordering; 2], o: &mut Out<T>) { for y in x { sh_Ordering(y, o) } }
fn mk_box_opt_Duration<T>(s: &mut Src<'_, T>) -> Box<Option<std::time::Duration>> { Box::new(mk_opt_Duration(s)) }
fn sh_box_opt_Duration<T>(x: Box<Option<std::time::Duration>>, o: &mut Out<T>) { sh_opt_Duration(*x, o); }
fn mk_opt_Duration<T>(s: &mut Src<'_, T>) -> Option<std::time::Duration> { if s.some() { Some(mk_Duration(s)) } else { None } }
fn sh_opt_Duration<T>(x: Option<std::time::Duration>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Duration(y, o) } None => o.say("none") } }
fn mk_vec_arr_Duration<T>(s: &mut Src<'_, T>) -> Vec<[std::time::Duration; 2]> { (0..s.count()).map(|_| mk_arr_Duration(s)).collect() }
fn sh_vec_arr_Duration<T>(x: Vec<[std::time::Duration; 2]>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_arr_Duration(y, o) } }
fn mk_arr_Duration<T>(s: &mut Src<'_, T>) -> [std::time::Duration; 2] { [mk_Duration(s), mk_Duration(s)] }
fn sh_arr_Duration<T>(x: [std::time::Duration; 2], o: &mut Out<T>) { for y in x { sh_Duration(y, o) } }
fn mk_box_vec_Duration<T>(s: &mut Src<'_, T>) -> Box<Vec<std::time::Duration>> { Box::new(mk_vec_Duration(s)) }
fn sh_box_vec_Duration<T>(x: Box<Vec<std::time::Duration>>, o: &mut Out<T>) { sh_vec_Duration(*x, o); }
fn mk_vec_Duration<T>(s: &mut Src<'_, T>) -> Vec<std::time::Duration> { (0..s.count()).map(|_| mk_Duration(s)).collect() }
fn sh_vec_Duration<T>(x: Vec<std::time::Duration>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Duration(y, o) } }
fn mk_vec_box_Duration<T>(s: &mut Src<'_, T>) -> Vec<Box<std::time::Duration>> { (0..s.count()).map(|_| mk_box_Duration(s)).collect() }
fn sh_vec_box_Duration<T>(x: Vec<Box<std::time::Duration>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_box_Duration(y, o) } }
fn mk_box_Duration<T>(s: &mut Src<'_, T>) -> Box<std::time::Duration> { Box::new(mk_Duration(s)) }
fn sh_box_Duration<T>(x: Box<std::time::Duration>, o: &mut Out<T>) { sh_Duration(*x, o); }
fn mk_box_arr_VecU64<T>(s: &mut Src<'_, T>) -> Box<[Vec<u64>; 2]> { Box::new(mk_arr_VecU64(s)) }
fn sh_box_arr_VecU64<T>(x: Box<[Vec<u64>; 2]>, o: &mut Out<T>) { sh_arr_VecU64(*x, o); }
fn mk_arr_VecU64<T>(s: &mut Src<'_, T>) -> [Vec<u64>; 2] { [mk_VecU64(s), mk_VecU64(s)] }
fn sh_arr_VecU64<T>(x: [Vec<u64>; 2], o: &mut Out<T>) { for y in x { sh_VecU64(y, o) } }
fn mk_box_vec_VecU64<T>(s: &mut Src<'_, T>) -> Box<Vec<Vec<u64>>> { Box::new(mk_vec_VecU64(s)) }
fn sh_box_vec_VecU64<T>(x: Box<Vec<Vec<u64>>>, o: &mut Out<T>) { sh_vec_VecU64(*x, o); }
fn mk_vec_VecU64<T>(s: &mut Src<'_, T>) -> Vec<Vec<u64>> { (0..s.count()).map(|_| mk_VecU64(s)).collect() }
fn sh_vec_VecU64<T>(x: Vec<Vec<u64>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_VecU64(y, o) } }
fn mk_box_box_VecU64<T>(s: &mut Src<'_, T>) -> Box<Box<Vec<u64>>> { Box::new(mk_box_VecU64(s)) }
fn sh_box_box_VecU64<T>(x: Box<Box<Vec<u64>>>, o: &mut Out<T>) { sh_box_VecU64(*x, o); }
fn mk_box_VecU64<T>(s: &mut Src<'_, T>) -> Box<Vec<u64>> { Box::new(mk_VecU64(s)) }
fn sh_box_VecU64<T>(x: Box<Vec<u64>>, o: &mut Out<T>) { sh_VecU64(*x, o); }
fn mk_opt_pair_Plain_u64<T>(s: &mut Src<'_, T>) -> Option<(Plain, u64)> { if s.some() { Some(mk_pair_Plain_u64(s)) } else { None } }
fn sh_opt_pair_Plain_u64<T>(x: Option<(Plain, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_Plain_u64(y, o) } None => o.say("none") } }
fn mk_pair_Plain_u64<T>(s: &mut Src<'_, T>) -> (Plain, u64) { (mk_Plain(s), mk_u64(s)) }
fn sh_pair_Plain_u64<T>(x: (Plain, u64), o: &mut Out<T>) { sh_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_pair_pair_u64_Plain_u64<T>(s: &mut Src<'_, T>) -> ((u64, Plain), u64) { (mk_pair_u64_Plain(s), mk_u64(s)) }
fn sh_pair_pair_u64_Plain_u64<T>(x: ((u64, Plain), u64), o: &mut Out<T>) { sh_pair_u64_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_pair_u64_Plain<T>(s: &mut Src<'_, T>) -> (u64, Plain) { (mk_u64(s), mk_Plain(s)) }
fn sh_pair_u64_Plain<T>(x: (u64, Plain), o: &mut Out<T>) { sh_u64(x.0, o); sh_Plain(x.1, o); }
fn mk_pair_u64_pair_Owned_u64<T>(s: &mut Src<'_, T>) -> (u64, (Owned, u64)) { (mk_u64(s), mk_pair_Owned_u64(s)) }
fn sh_pair_u64_pair_Owned_u64<T>(x: (u64, (Owned, u64)), o: &mut Out<T>) { sh_u64(x.0, o); sh_pair_Owned_u64(x.1, o); }
fn mk_pair_Owned_u64<T>(s: &mut Src<'_, T>) -> (Owned, u64) { (mk_Owned(s), mk_u64(s)) }
fn sh_pair_Owned_u64<T>(x: (Owned, u64), o: &mut Out<T>) { sh_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_vec_pair_u64_Owned<T>(s: &mut Src<'_, T>) -> Vec<(u64, Owned)> { (0..s.count()).map(|_| mk_pair_u64_Owned(s)).collect() }
fn sh_vec_pair_u64_Owned<T>(x: Vec<(u64, Owned)>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_pair_u64_Owned(y, o) } }
fn mk_pair_u64_Owned<T>(s: &mut Src<'_, T>) -> (u64, Owned) { (mk_u64(s), mk_Owned(s)) }
fn sh_pair_u64_Owned<T>(x: (u64, Owned), o: &mut Out<T>) { sh_u64(x.0, o); sh_Owned(x.1, o); }
fn mk_box_pair_Enum_u64<T>(s: &mut Src<'_, T>) -> Box<(Enum, u64)> { Box::new(mk_pair_Enum_u64(s)) }
fn sh_box_pair_Enum_u64<T>(x: Box<(Enum, u64)>, o: &mut Out<T>) { sh_pair_Enum_u64(*x, o); }
fn mk_pair_Enum_u64<T>(s: &mut Src<'_, T>) -> (Enum, u64) { (mk_Enum(s), mk_u64(s)) }
fn sh_pair_Enum_u64<T>(x: (Enum, u64), o: &mut Out<T>) { sh_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_Enum<T>(s: &mut Src<'_, T>) -> Enum { { let n = s.next(); match n % 3 { 0 => Enum::Empty, 1 => Enum::Number(n), _ => Enum::Text { text: long(n) } } } }
fn sh_Enum<T>(x: Enum, o: &mut Out<T>) { match x { Enum::Empty => o.say("empty"), Enum::Number(n) => o.say(n), Enum::Text { text } => o.say(text) } }
fn mk_box_res_Enum_String<T>(s: &mut Src<'_, T>) -> Box<Result<Enum, String>> { Box::new(mk_res_Enum_String(s)) }
fn sh_box_res_Enum_String<T>(x: Box<Result<Enum, String>>, o: &mut Out<T>) { sh_res_Enum_String(*x, o); }
fn mk_res_Enum_String<T>(s: &mut Src<'_, T>) -> Result<Enum, String> { if s.some() { Ok(mk_Enum(s)) } else { Err(mk_String(s)) } }
fn sh_res_Enum_String<T>(x: Result<Enum, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Enum(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_Copied_Enum<T>(s: &mut Src<'_, T>) -> (Copied, Enum) { (mk_Copied(s), mk_Enum(s)) }
fn sh_pair_Copied_Enum<T>(x: (Copied, Enum), o: &mut Out<T>) { sh_Copied(x.0, o); sh_Enum(x.1, o); }
fn mk_Copied<T>(s: &mut Src<'_, T>) -> Copied { Copied::new(s.next()) }
fn sh_Copied<T>(x: Copied, o: &mut Out<T>) { o.say(x.number()); }
fn mk_pair_Obj_Copied<T>(s: &mut Src<'_, T>) -> (Obj, Copied) { (mk_Obj(s), mk_Copied(s)) }
fn sh_pair_Obj_Copied<T>(x: (Obj, Copied), o: &mut Out<T>) { sh_Obj(x.0, o); sh_Copied(x.1, o); }
fn mk_Obj<T>(s: &mut Src<'_, T>) -> Obj { Obj::new(s.next()) }
fn sh_Obj<T>(x: Obj, o: &mut Out<T>) { o.say(x.name()); }
fn mk_pair_T_Obj<T>(s: &mut Src<'_, T>) -> (T, Obj) { (mk_T(s), mk_Obj(s)) }
fn sh_pair_T_Obj<T>(x: (T, Obj), o: &mut Out<T>) { sh_T(x.0, o); sh_Obj(x.1, o); }
fn mk_T<T>(s: &mut Src<'_, T>) -> T { s.value() }
fn sh_T<T>(x: T, o: &mut Out<T>) { o.say("T"); o.values.push(x); }
fn mk_pair_VecT_T<T>(s: &mut Src<'_, T>) -> (Vec<T>, T) { (mk_VecT(s), mk_T(s)) }
fn sh_pair_VecT_T<T>(x: (Vec<T>, T), o: &mut Out<T>) { sh_VecT(x.0, o); sh_T(x.1, o); }
fn mk_VecT<T>(s: &mut Src<'_, T>) -> Vec<T> { (0..s.count()).map(|_| s.value()).collect() }
fn sh_VecT<T>(x: Vec<T>, o: &mut Out<T>) { o.say(x.len()); for y in x { o.say("T"); o.values.push(y); } }
fn mk_pair_Shelf_VecT<T>(s: &mut Src<'_, T>) -> (Shelf<T>, Vec<T>) { (mk_Shelf(s), mk_VecT(s)) }
fn sh_pair_Shelf_VecT<T>(x: (Shelf<T>, Vec<T>), o: &mut Out<T>) { sh_Shelf(x.0, o); sh_VecT(x.1, o); }
fn mk_Shelf<T>(s: &mut Src<'_, T>) -> Shelf<T> { Rack((0..s.count()).map(|_| s.value()).collect()) }
fn sh_Shelf<T>(x: Shelf<T>, o: &mut Out<T>) { o.say(x.0.len()); for y in x.0 { o.say("T"); o.values.push(y); } }
fn mk_pair_str_Shelf<'a, T>(s: &mut Src<'a, T>) -> (&'a str, Shelf<T>) { (mk_str(s), mk_Shelf(s)) }
fn sh_pair_str_Shelf<T>(x: (&str, Shelf<T>), o: &mut Out<T>) { sh_str(x.0, o); sh_Shelf(x.1, o); }
fn mk_str<'a, T>(s: &mut Src<'a, T>) -> &'a str { keep(String::leak(long(s.next()))) }
fn sh_str<T>(x: &str, o: &mut Out<T>) { o.say(x); }
fn mk_pair_SliceU64_str<'a, T>(s: &mut Src<'a, T>) -> (&'a [u64], &'a str) { (mk_SliceU64(s), mk_str(s)) }
fn sh_pair_SliceU64_str<T>(x: (&[u64], &str), o: &mut Out<T>) { sh_SliceU64(x.0, o); sh_str(x.1, o); }
fn mk_SliceU64<'a, T>(s: &mut Src<'a, T>) -> &'a [u64] { { let all: Vec<u64> = (0..s.count()).map(|_| s.next()).collect(); keep(Vec::leak(all)) } }
fn sh_SliceU64<T>(x: &[u64], o: &mut Out<T>) { o.say(x.len()); for y in x { o.say(y); } }
fn mk_pair_RefT_SliceU64<'a, T>(s: &mut Src<'a, T>) -> (&'a T, &'a [u64]) { (mk_RefT(s), mk_SliceU64(s)) }
fn sh_pair_RefT_SliceU64<T: Clone>(x: (&T, &[u64]), o: &mut Out<T>) { sh_RefT(x.0, o); sh_SliceU64(x.1, o); }
fn mk_RefT<'a, T>(s: &mut Src<'a, T>) -> &'a T { s.lent() }
fn sh_RefT<T: Clone>(x: &T, o: &mut Out<T>) { o.say("T"); o.values.push(x.clone()); }
fn mk_pair_SliceT_RefT<'a, T>(s: &mut Src<'a, T>) -> (&'a [T], &'a T) { (mk_SliceT(s), mk_RefT(s)) }
fn sh_pair_SliceT_RefT<T: Clone>(x: (&[T], &T), o: &mut Out<T>) { sh_SliceT(x.0, o); sh_RefT(x.1, o); }
fn mk_SliceT<'a, T>(s: &mut Src<'a, T>) -> &'a [T] { s.lent_all() }
fn sh_SliceT<T: Clone>(x: &[T], o: &mut Out<T>) { o.say(x.len()); for y in x { o.say("T"); o.values.push(y.clone()); } }
fn mk_pair_RefObj_SliceT<'a, T>(s: &mut Src<'a, T>) -> (&'a Obj, &'a [T]) { (mk_RefObj(s), mk_SliceT(s)) }
fn sh_pair_RefObj_SliceT<T: Clone>(x: (&Obj, &[T]), o: &mut Out<T>) { sh_RefObj(x.0, o); sh_SliceT(x.1, o); }
fn mk_RefObj<'a, T>(s: &mut Src<'a, T>) -> &'a Obj { keep(Box::leak(Box::new(Obj::new(s.next())))) }
fn sh_RefObj<T>(x: &Obj, o: &mut Out<T>) { o.say(x.name()); }
fn mk_pair_MutT_RefObj<'a, T>(s: &mut Src<'a, T>) -> (&'a mut T, &'a Obj) { (mk_MutT(s), mk_RefObj(s)) }
fn mk_MutT<'a, T>(s: &mut Src<'a, T>) -> &'a mut T { s.changed() }
fn mk_vec_T<T>(s: &mut Src<'_, T>) -> Vec<T> { (0..s.count()).map(|_| mk_T(s)).collect() }
fn sh_vec_T<T>(x: Vec<T>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_T(y, o) } }
fn mk_opt_opt_Ordering<T>(s: &mut Src<'_, T>) -> Option<Option<std::cmp::Ordering>> { if s.some() { Some(mk_opt_Ordering(s)) } else { None } }
fn sh_opt_opt_Ordering<T>(x: Option<Option<std::cmp::Ordering>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_Ordering(y, o) } None => o.say("none") } }
fn mk_opt_Ordering<T>(s: &mut Src<'_, T>) -> Option<std::cmp::Ordering> { if s.some() { Some(mk_Ordering(s)) } else { None } }
fn sh_opt_Ordering<T>(x: Option<std::cmp::Ordering>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Ordering(y, o) } None => o.say("none") } }
fn mk_opt_opt_VecU64<T>(s: &mut Src<'_, T>) -> Option<Option<Vec<u64>>> { if s.some() { Some(mk_opt_VecU64(s)) } else { None } }
fn sh_opt_opt_VecU64<T>(x: Option<Option<Vec<u64>>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_VecU64(y, o) } None => o.say("none") } }
fn mk_opt_VecU64<T>(s: &mut Src<'_, T>) -> Option<Vec<u64>> { if s.some() { Some(mk_VecU64(s)) } else { None } }
fn sh_opt_VecU64<T>(x: Option<Vec<u64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_VecU64(y, o) } None => o.say("none") } }
fn mk_opt_opt_VecString<T>(s: &mut Src<'_, T>) -> Option<Option<Vec<String>>> { if s.some() { Some(mk_opt_VecString(s)) } else { None } }
fn sh_opt_opt_VecString<T>(x: Option<Option<Vec<String>>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_VecString(y, o) } None => o.say("none") } }
fn mk_opt_VecString<T>(s: &mut Src<'_, T>) -> Option<Vec<String>> { if s.some() { Some(mk_VecString(s)) } else { None } }
fn sh_opt_VecString<T>(x: Option<Vec<String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_VecString(y, o) } None => o.say("none") } }
fn mk_opt_arr_VecString<T>(s: &mut Src<'_, T>) -> Option<[Vec<String>; 2]> { if s.some() { Some(mk_arr_VecString(s)) } else { None } }
fn sh_opt_arr_VecString<T>(x: Option<[Vec<String>; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_VecString(y, o) } None => o.say("none") } }
fn mk_arr_VecString<T>(s: &mut Src<'_, T>) -> [Vec<String>; 2] { [mk_VecString(s), mk_VecString(s)] }
fn sh_arr_VecString<T>(x: [Vec<String>; 2], o: &mut Out<T>) { for y in x { sh_VecString(y, o) } }
fn mk_opt_opt_Plain<T>(s: &mut Src<'_, T>) -> Option<Option<Plain>> { if s.some() { Some(mk_opt_Plain(s)) } else { None } }
fn sh_opt_opt_Plain<T>(x: Option<Option<Plain>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_Plain(y, o) } None => o.say("none") } }
fn mk_opt_Plain<T>(s: &mut Src<'_, T>) -> Option<Plain> { if s.some() { Some(mk_Plain(s)) } else { None } }
fn sh_opt_Plain<T>(x: Option<Plain>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Plain(y, o) } None => o.say("none") } }
fn mk_opt_arr_Plain<T>(s: &mut Src<'_, T>) -> Option<[Plain; 2]> { if s.some() { Some(mk_arr_Plain(s)) } else { None } }
fn sh_opt_arr_Plain<T>(x: Option<[Plain; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_Plain(y, o) } None => o.say("none") } }
fn mk_arr_Plain<T>(s: &mut Src<'_, T>) -> [Plain; 2] { [mk_Plain(s), mk_Plain(s)] }
fn sh_arr_Plain<T>(x: [Plain; 2], o: &mut Out<T>) { for y in x { sh_Plain(y, o) } }
fn mk_opt_opt_Owned<T>(s: &mut Src<'_, T>) -> Option<Option<Owned>> { if s.some() { Some(mk_opt_Owned(s)) } else { None } }
fn sh_opt_opt_Owned<T>(x: Option<Option<Owned>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_Owned(y, o) } None => o.say("none") } }
fn mk_opt_Owned<T>(s: &mut Src<'_, T>) -> Option<Owned> { if s.some() { Some(mk_Owned(s)) } else { None } }
fn sh_opt_Owned<T>(x: Option<Owned>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Owned(y, o) } None => o.say("none") } }
fn mk_opt_arr_Owned<T>(s: &mut Src<'_, T>) -> Option<[Owned; 2]> { if s.some() { Some(mk_arr_Owned(s)) } else { None } }
fn sh_opt_arr_Owned<T>(x: Option<[Owned; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_Owned(y, o) } None => o.say("none") } }
fn mk_arr_Owned<T>(s: &mut Src<'_, T>) -> [Owned; 2] { [mk_Owned(s), mk_Owned(s)] }
fn sh_arr_Owned<T>(x: [Owned; 2], o: &mut Out<T>) { for y in x { sh_Owned(y, o) } }
fn mk_opt_opt_Enum<T>(s: &mut Src<'_, T>) -> Option<Option<Enum>> { if s.some() { Some(mk_opt_Enum(s)) } else { None } }
fn sh_opt_opt_Enum<T>(x: Option<Option<Enum>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_Enum(y, o) } None => o.say("none") } }
fn mk_opt_Enum<T>(s: &mut Src<'_, T>) -> Option<Enum> { if s.some() { Some(mk_Enum(s)) } else { None } }
fn sh_opt_Enum<T>(x: Option<Enum>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Enum(y, o) } None => o.say("none") } }
fn mk_opt_arr_Enum<T>(s: &mut Src<'_, T>) -> Option<[Enum; 2]> { if s.some() { Some(mk_arr_Enum(s)) } else { None } }
fn sh_opt_arr_Enum<T>(x: Option<[Enum; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_Enum(y, o) } None => o.say("none") } }
fn mk_arr_Enum<T>(s: &mut Src<'_, T>) -> [Enum; 2] { [mk_Enum(s), mk_Enum(s)] }
fn sh_arr_Enum<T>(x: [Enum; 2], o: &mut Out<T>) { for y in x { sh_Enum(y, o) } }
fn mk_opt_opt_Copied<T>(s: &mut Src<'_, T>) -> Option<Option<Copied>> { if s.some() { Some(mk_opt_Copied(s)) } else { None } }
fn sh_opt_opt_Copied<T>(x: Option<Option<Copied>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_Copied(y, o) } None => o.say("none") } }
fn mk_opt_Copied<T>(s: &mut Src<'_, T>) -> Option<Copied> { if s.some() { Some(mk_Copied(s)) } else { None } }
fn sh_opt_Copied<T>(x: Option<Copied>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Copied(y, o) } None => o.say("none") } }
fn mk_opt_opt_Obj<T>(s: &mut Src<'_, T>) -> Option<Option<Obj>> { if s.some() { Some(mk_opt_Obj(s)) } else { None } }
fn sh_opt_opt_Obj<T>(x: Option<Option<Obj>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_Obj(y, o) } None => o.say("none") } }
fn mk_opt_Obj<T>(s: &mut Src<'_, T>) -> Option<Obj> { if s.some() { Some(mk_Obj(s)) } else { None } }
fn sh_opt_Obj<T>(x: Option<Obj>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Obj(y, o) } None => o.say("none") } }
fn mk_opt_opt_T<T>(s: &mut Src<'_, T>) -> Option<Option<T>> { if s.some() { Some(mk_opt_T(s)) } else { None } }
fn sh_opt_opt_T<T>(x: Option<Option<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_T(y, o) } None => o.say("none") } }
fn mk_opt_T<T>(s: &mut Src<'_, T>) -> Option<T> { if s.some() { Some(mk_T(s)) } else { None } }
fn sh_opt_T<T>(x: Option<T>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_T(y, o) } None => o.say("none") } }
fn mk_opt_arr_T<T>(s: &mut Src<'_, T>) -> Option<[T; 2]> { if s.some() { Some(mk_arr_T(s)) } else { None } }
fn sh_opt_arr_T<T>(x: Option<[T; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_T(y, o) } None => o.say("none") } }
fn mk_arr_T<T>(s: &mut Src<'_, T>) -> [T; 2] { [mk_T(s), mk_T(s)] }
fn sh_arr_T<T>(x: [T; 2], o: &mut Out<T>) { for y in x { sh_T(y, o) } }
fn mk_opt_opt_VecT<T>(s: &mut Src<'_, T>) -> Option<Option<Vec<T>>> { if s.some() { Some(mk_opt_VecT(s)) } else { None } }
fn sh_opt_opt_VecT<T>(x: Option<Option<Vec<T>>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_VecT(y, o) } None => o.say("none") } }
fn mk_opt_VecT<T>(s: &mut Src<'_, T>) -> Option<Vec<T>> { if s.some() { Some(mk_VecT(s)) } else { None } }
fn sh_opt_VecT<T>(x: Option<Vec<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_VecT(y, o) } None => o.say("none") } }
fn mk_opt_arr_VecT<T>(s: &mut Src<'_, T>) -> Option<[Vec<T>; 2]> { if s.some() { Some(mk_arr_VecT(s)) } else { None } }
fn sh_opt_arr_VecT<T>(x: Option<[Vec<T>; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_VecT(y, o) } None => o.say("none") } }
fn mk_arr_VecT<T>(s: &mut Src<'_, T>) -> [Vec<T>; 2] { [mk_VecT(s), mk_VecT(s)] }
fn sh_arr_VecT<T>(x: [Vec<T>; 2], o: &mut Out<T>) { for y in x { sh_VecT(y, o) } }
fn mk_pair_opt_Shelf_u64<T>(s: &mut Src<'_, T>) -> (Option<Shelf<T>>, u64) { (mk_opt_Shelf(s), mk_u64(s)) }
fn sh_pair_opt_Shelf_u64<T>(x: (Option<Shelf<T>>, u64), o: &mut Out<T>) { sh_opt_Shelf(x.0, o); sh_u64(x.1, o); }
fn mk_opt_Shelf<T>(s: &mut Src<'_, T>) -> Option<Shelf<T>> { if s.some() { Some(mk_Shelf(s)) } else { None } }
fn sh_opt_Shelf<T>(x: Option<Shelf<T>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_Shelf(y, o) } None => o.say("none") } }
fn mk_opt_opt_str<'a, T>(s: &mut Src<'a, T>) -> Option<Option<&'a str>> { if s.some() { Some(mk_opt_str(s)) } else { None } }
fn sh_opt_opt_str<T>(x: Option<Option<&str>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_str(y, o) } None => o.say("none") } }
fn mk_opt_str<'a, T>(s: &mut Src<'a, T>) -> Option<&'a str> { if s.some() { Some(mk_str(s)) } else { None } }
fn sh_opt_str<T>(x: Option<&str>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_str(y, o) } None => o.say("none") } }
fn mk_pair_opt_SliceU64_u64<'a, T>(s: &mut Src<'a, T>) -> (Option<&'a [u64]>, u64) { (mk_opt_SliceU64(s), mk_u64(s)) }
fn sh_pair_opt_SliceU64_u64<T>(x: (Option<&[u64]>, u64), o: &mut Out<T>) { sh_opt_SliceU64(x.0, o); sh_u64(x.1, o); }
fn mk_opt_SliceU64<'a, T>(s: &mut Src<'a, T>) -> Option<&'a [u64]> { if s.some() { Some(mk_SliceU64(s)) } else { None } }
fn sh_opt_SliceU64<T>(x: Option<&[u64]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_SliceU64(y, o) } None => o.say("none") } }
fn mk_opt_pair_u64_MutT<'a, T>(s: &mut Src<'a, T>) -> Option<(u64, &'a mut T)> { if s.some() { Some(mk_pair_u64_MutT(s)) } else { None } }
fn mk_pair_u64_MutT<'a, T>(s: &mut Src<'a, T>) -> (u64, &'a mut T) { (mk_u64(s), mk_MutT(s)) }
fn mk_vec_VecString<T>(s: &mut Src<'_, T>) -> Vec<Vec<String>> { (0..s.count()).map(|_| mk_VecString(s)).collect() }
fn sh_vec_VecString<T>(x: Vec<Vec<String>>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_VecString(y, o) } }
fn mk_box_VecString<T>(s: &mut Src<'_, T>) -> Box<Vec<String>> { Box::new(mk_VecString(s)) }
fn sh_box_VecString<T>(x: Box<Vec<String>>, o: &mut Out<T>) { sh_VecString(*x, o); }
fn mk_vec_Plain<T>(s: &mut Src<'_, T>) -> Vec<Plain> { (0..s.count()).map(|_| mk_Plain(s)).collect() }
fn sh_vec_Plain<T>(x: Vec<Plain>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Plain(y, o) } }
fn mk_box_Plain<T>(s: &mut Src<'_, T>) -> Box<Plain> { Box::new(mk_Plain(s)) }
fn sh_box_Plain<T>(x: Box<Plain>, o: &mut Out<T>) { sh_Plain(*x, o); }
fn mk_vec_Owned<T>(s: &mut Src<'_, T>) -> Vec<Owned> { (0..s.count()).map(|_| mk_Owned(s)).collect() }
fn sh_vec_Owned<T>(x: Vec<Owned>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Owned(y, o) } }
fn mk_box_Owned<T>(s: &mut Src<'_, T>) -> Box<Owned> { Box::new(mk_Owned(s)) }
fn sh_box_Owned<T>(x: Box<Owned>, o: &mut Out<T>) { sh_Owned(*x, o); }
fn mk_vec_Enum<T>(s: &mut Src<'_, T>) -> Vec<Enum> { (0..s.count()).map(|_| mk_Enum(s)).collect() }
fn sh_vec_Enum<T>(x: Vec<Enum>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_Enum(y, o) } }
fn mk_box_Enum<T>(s: &mut Src<'_, T>) -> Box<Enum> { Box::new(mk_Enum(s)) }
fn sh_box_Enum<T>(x: Box<Enum>, o: &mut Out<T>) { sh_Enum(*x, o); }
fn mk_res_Obj_String<T>(s: &mut Src<'_, T>) -> Result<Obj, String> { if s.some() { Ok(mk_Obj(s)) } else { Err(mk_String(s)) } }
fn sh_res_Obj_String<T>(x: Result<Obj, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Obj(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_T_String<T>(s: &mut Src<'_, T>) -> Result<T, String> { if s.some() { Ok(mk_T(s)) } else { Err(mk_String(s)) } }
fn sh_res_T_String<T>(x: Result<T, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_T(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_VecT_String<T>(s: &mut Src<'_, T>) -> Result<Vec<T>, String> { if s.some() { Ok(mk_VecT(s)) } else { Err(mk_String(s)) } }
fn sh_res_VecT_String<T>(x: Result<Vec<T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_VecT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_Shelf_String<T>(s: &mut Src<'_, T>) -> Result<Shelf<T>, String> { if s.some() { Ok(mk_Shelf(s)) } else { Err(mk_String(s)) } }
fn sh_res_Shelf_String<T>(x: Result<Shelf<T>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Shelf(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_RefT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a T> { if s.some() { Some(mk_RefT(s)) } else { None } }
fn sh_opt_RefT<T: Clone>(x: Option<&T>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_RefT(y, o) } None => o.say("none") } }
fn mk_opt_SliceT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a [T]> { if s.some() { Some(mk_SliceT(s)) } else { None } }
fn sh_opt_SliceT<T: Clone>(x: Option<&[T]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_SliceT(y, o) } None => o.say("none") } }
fn mk_opt_RefObj<'a, T>(s: &mut Src<'a, T>) -> Option<&'a Obj> { if s.some() { Some(mk_RefObj(s)) } else { None } }
fn sh_opt_RefObj<T>(x: Option<&Obj>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_RefObj(y, o) } None => o.say("none") } }
fn mk_opt_MutT<'a, T>(s: &mut Src<'a, T>) -> Option<&'a mut T> { if s.some() { Some(mk_MutT(s)) } else { None } }
fn mk_opt_MutObj<'a, T>(s: &mut Src<'a, T>) -> Option<&'a mut Obj> { if s.some() { Some(mk_MutObj(s)) } else { None } }
fn mk_MutObj<'a, T>(s: &mut Src<'a, T>) -> &'a mut Obj { keep(Box::leak(Box::new(Obj::new(s.next())))) }
fn mk_opt_opt_char<T>(s: &mut Src<'_, T>) -> Option<Option<char>> { if s.some() { Some(mk_opt_char(s)) } else { None } }
fn sh_opt_opt_char<T>(x: Option<Option<char>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_char(y, o) } None => o.say("none") } }
fn mk_pair_opt_char_u64<T>(s: &mut Src<'_, T>) -> (Option<char>, u64) { (mk_opt_char(s), mk_u64(s)) }
fn sh_pair_opt_char_u64<T>(x: (Option<char>, u64), o: &mut Out<T>) { sh_opt_char(x.0, o); sh_u64(x.1, o); }
fn mk_res_opt_char_String<T>(s: &mut Src<'_, T>) -> Result<Option<char>, String> { if s.some() { Ok(mk_opt_char(s)) } else { Err(mk_String(s)) } }
fn sh_res_opt_char_String<T>(x: Result<Option<char>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_opt_char(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_opt_f64<T>(s: &mut Src<'_, T>) -> Option<Option<f64>> { if s.some() { Some(mk_opt_f64(s)) } else { None } }
fn sh_opt_opt_f64<T>(x: Option<Option<f64>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_opt_f64(y, o) } None => o.say("none") } }
fn mk_pair_opt_f64_u64<T>(s: &mut Src<'_, T>) -> (Option<f64>, u64) { (mk_opt_f64(s), mk_u64(s)) }
fn sh_pair_opt_f64_u64<T>(x: (Option<f64>, u64), o: &mut Out<T>) { sh_opt_f64(x.0, o); sh_u64(x.1, o); }
fn mk_opt_pair_f64_u64<T>(s: &mut Src<'_, T>) -> Option<(f64, u64)> { if s.some() { Some(mk_pair_f64_u64(s)) } else { None } }
fn sh_opt_pair_f64_u64<T>(x: Option<(f64, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_f64_u64(y, o) } None => o.say("none") } }
fn mk_pair_opt_unit_u64<T>(s: &mut Src<'_, T>) -> (Option<()>, u64) { (mk_opt_unit(s), mk_u64(s)) }
fn sh_pair_opt_unit_u64<T>(x: (Option<()>, u64), o: &mut Out<T>) { sh_opt_unit(x.0, o); sh_u64(x.1, o); }
fn mk_arr_opt_unit<T>(s: &mut Src<'_, T>) -> [Option<()>; 2] { [mk_opt_unit(s), mk_opt_unit(s)] }
fn sh_arr_opt_unit<T>(x: [Option<()>; 2], o: &mut Out<T>) { for y in x { sh_opt_unit(y, o) } }
fn mk_opt_pair_unit_u64<T>(s: &mut Src<'_, T>) -> Option<((), u64)> { if s.some() { Some(mk_pair_unit_u64(s)) } else { None } }
fn sh_opt_pair_unit_u64<T>(x: Option<((), u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_unit_u64(y, o) } None => o.say("none") } }
fn mk_pair_pair_unit_u64_u64<T>(s: &mut Src<'_, T>) -> (((), u64), u64) { (mk_pair_unit_u64(s), mk_u64(s)) }
fn sh_pair_pair_unit_u64_u64<T>(x: (((), u64), u64), o: &mut Out<T>) { sh_pair_unit_u64(x.0, o); sh_u64(x.1, o); }
fn mk_pair_opt_Ordering_u64<T>(s: &mut Src<'_, T>) -> (Option<std::cmp::Ordering>, u64) { (mk_opt_Ordering(s), mk_u64(s)) }
fn sh_pair_opt_Ordering_u64<T>(x: (Option<std::cmp::Ordering>, u64), o: &mut Out<T>) { sh_opt_Ordering(x.0, o); sh_u64(x.1, o); }
fn mk_arr_opt_Ordering<T>(s: &mut Src<'_, T>) -> [Option<std::cmp::Ordering>; 2] { [mk_opt_Ordering(s), mk_opt_Ordering(s)] }
fn sh_arr_opt_Ordering<T>(x: [Option<std::cmp::Ordering>; 2], o: &mut Out<T>) { for y in x { sh_opt_Ordering(y, o) } }
fn mk_opt_pair_Ordering_u64<T>(s: &mut Src<'_, T>) -> Option<(std::cmp::Ordering, u64)> { if s.some() { Some(mk_pair_Ordering_u64(s)) } else { None } }
fn sh_opt_pair_Ordering_u64<T>(x: Option<(std::cmp::Ordering, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_Ordering_u64(y, o) } None => o.say("none") } }
fn mk_pair_pair_Ordering_u64_u64<T>(s: &mut Src<'_, T>) -> ((std::cmp::Ordering, u64), u64) { (mk_pair_Ordering_u64(s), mk_u64(s)) }
fn sh_pair_pair_Ordering_u64_u64<T>(x: ((std::cmp::Ordering, u64), u64), o: &mut Out<T>) { sh_pair_Ordering_u64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_pair_Ordering_u64<T>(s: &mut Src<'_, T>) -> [(std::cmp::Ordering, u64); 2] { [mk_pair_Ordering_u64(s), mk_pair_Ordering_u64(s)] }
fn sh_arr_pair_Ordering_u64<T>(x: [(std::cmp::Ordering, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_Ordering_u64(y, o) } }
fn mk_opt_arr_Ordering<T>(s: &mut Src<'_, T>) -> Option<[std::cmp::Ordering; 2]> { if s.some() { Some(mk_arr_Ordering(s)) } else { None } }
fn sh_opt_arr_Ordering<T>(x: Option<[std::cmp::Ordering; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_Ordering(y, o) } None => o.say("none") } }
fn mk_arr_opt_Duration<T>(s: &mut Src<'_, T>) -> [Option<std::time::Duration>; 2] { [mk_opt_Duration(s), mk_opt_Duration(s)] }
fn sh_arr_opt_Duration<T>(x: [Option<std::time::Duration>; 2], o: &mut Out<T>) { for y in x { sh_opt_Duration(y, o) } }
fn mk_opt_pair_Duration_u64<T>(s: &mut Src<'_, T>) -> Option<(std::time::Duration, u64)> { if s.some() { Some(mk_pair_Duration_u64(s)) } else { None } }
fn sh_opt_pair_Duration_u64<T>(x: Option<(std::time::Duration, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_Duration_u64(y, o) } None => o.say("none") } }
fn mk_pair_pair_Duration_u64_u64<T>(s: &mut Src<'_, T>) -> ((std::time::Duration, u64), u64) { (mk_pair_Duration_u64(s), mk_u64(s)) }
fn sh_pair_pair_Duration_u64_u64<T>(x: ((std::time::Duration, u64), u64), o: &mut Out<T>) { sh_pair_Duration_u64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_pair_Duration_u64<T>(s: &mut Src<'_, T>) -> [(std::time::Duration, u64); 2] { [mk_pair_Duration_u64(s), mk_pair_Duration_u64(s)] }
fn sh_arr_pair_Duration_u64<T>(x: [(std::time::Duration, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_Duration_u64(y, o) } }
fn mk_opt_arr_Duration<T>(s: &mut Src<'_, T>) -> Option<[std::time::Duration; 2]> { if s.some() { Some(mk_arr_Duration(s)) } else { None } }
fn sh_opt_arr_Duration<T>(x: Option<[std::time::Duration; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_Duration(y, o) } None => o.say("none") } }
fn mk_pair_opt_String_u64<T>(s: &mut Src<'_, T>) -> (Option<String>, u64) { (mk_opt_String(s), mk_u64(s)) }
fn sh_pair_opt_String_u64<T>(x: (Option<String>, u64), o: &mut Out<T>) { sh_opt_String(x.0, o); sh_u64(x.1, o); }
fn mk_opt_String<T>(s: &mut Src<'_, T>) -> Option<String> { if s.some() { Some(mk_String(s)) } else { None } }
fn sh_opt_String<T>(x: Option<String>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_String(y, o) } None => o.say("none") } }
fn mk_opt_arr_String<T>(s: &mut Src<'_, T>) -> Option<[String; 2]> { if s.some() { Some(mk_arr_String(s)) } else { None } }
fn sh_opt_arr_String<T>(x: Option<[String; 2]>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_arr_String(y, o) } None => o.say("none") } }
fn mk_arr_String<T>(s: &mut Src<'_, T>) -> [String; 2] { [mk_String(s), mk_String(s)] }
fn sh_arr_String<T>(x: [String; 2], o: &mut Out<T>) { for y in x { sh_String(y, o) } }
fn mk_pair_res_String_String_u64<T>(s: &mut Src<'_, T>) -> (Result<String, String>, u64) { (mk_res_String_String(s), mk_u64(s)) }
fn sh_pair_res_String_String_u64<T>(x: (Result<String, String>, u64), o: &mut Out<T>) { sh_res_String_String(x.0, o); sh_u64(x.1, o); }
fn mk_res_String_String<T>(s: &mut Src<'_, T>) -> Result<String, String> { if s.some() { Ok(mk_String(s)) } else { Err(mk_String(s)) } }
fn sh_res_String_String<T>(x: Result<String, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_String(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_pair_VecU64_u64<T>(s: &mut Src<'_, T>) -> Option<(Vec<u64>, u64)> { if s.some() { Some(mk_pair_VecU64_u64(s)) } else { None } }
fn sh_opt_pair_VecU64_u64<T>(x: Option<(Vec<u64>, u64)>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_pair_VecU64_u64(y, o) } None => o.say("none") } }
fn mk_pair_pair_VecU64_u64_u64<T>(s: &mut Src<'_, T>) -> ((Vec<u64>, u64), u64) { (mk_pair_VecU64_u64(s), mk_u64(s)) }
fn sh_pair_pair_VecU64_u64_u64<T>(x: ((Vec<u64>, u64), u64), o: &mut Out<T>) { sh_pair_VecU64_u64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_pair_VecU64_u64<T>(s: &mut Src<'_, T>) -> [(Vec<u64>, u64); 2] { [mk_pair_VecU64_u64(s), mk_pair_VecU64_u64(s)] }
fn sh_arr_pair_VecU64_u64<T>(x: [(Vec<u64>, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_VecU64_u64(y, o) } }
fn mk_pair_arr_VecU64_u64<T>(s: &mut Src<'_, T>) -> ([Vec<u64>; 2], u64) { (mk_arr_VecU64(s), mk_u64(s)) }
fn sh_pair_arr_VecU64_u64<T>(x: ([Vec<u64>; 2], u64), o: &mut Out<T>) { sh_arr_VecU64(x.0, o); sh_u64(x.1, o); }
fn mk_pair_pair_VecString_u64_u64<T>(s: &mut Src<'_, T>) -> ((Vec<String>, u64), u64) { (mk_pair_VecString_u64(s), mk_u64(s)) }
fn sh_pair_pair_VecString_u64_u64<T>(x: ((Vec<String>, u64), u64), o: &mut Out<T>) { sh_pair_VecString_u64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_pair_VecString_u64<T>(s: &mut Src<'_, T>) -> [(Vec<String>, u64); 2] { [mk_pair_VecString_u64(s), mk_pair_VecString_u64(s)] }
fn sh_arr_pair_VecString_u64<T>(x: [(Vec<String>, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_VecString_u64(y, o) } }
fn mk_res_pair_VecString_u64_String<T>(s: &mut Src<'_, T>) -> Result<(Vec<String>, u64), String> { if s.some() { Ok(mk_pair_VecString_u64(s)) } else { Err(mk_String(s)) } }
fn sh_res_pair_VecString_u64_String<T>(x: Result<(Vec<String>, u64), String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_pair_VecString_u64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_pair_arr_VecString_u64<T>(s: &mut Src<'_, T>) -> ([Vec<String>; 2], u64) { (mk_arr_VecString(s), mk_u64(s)) }
fn sh_pair_arr_VecString_u64<T>(x: ([Vec<String>; 2], u64), o: &mut Out<T>) { sh_arr_VecString(x.0, o); sh_u64(x.1, o); }
fn mk_pair_pair_Plain_u64_u64<T>(s: &mut Src<'_, T>) -> ((Plain, u64), u64) { (mk_pair_Plain_u64(s), mk_u64(s)) }
fn sh_pair_pair_Plain_u64_u64<T>(x: ((Plain, u64), u64), o: &mut Out<T>) { sh_pair_Plain_u64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_pair_Plain_u64<T>(s: &mut Src<'_, T>) -> [(Plain, u64); 2] { [mk_pair_Plain_u64(s), mk_pair_Plain_u64(s)] }
fn sh_arr_pair_Plain_u64<T>(x: [(Plain, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_Plain_u64(y, o) } }
fn mk_pair_arr_Plain_u64<T>(s: &mut Src<'_, T>) -> ([Plain; 2], u64) { (mk_arr_Plain(s), mk_u64(s)) }
fn sh_pair_arr_Plain_u64<T>(x: ([Plain; 2], u64), o: &mut Out<T>) { sh_arr_Plain(x.0, o); sh_u64(x.1, o); }
fn mk_arr_arr_Plain<T>(s: &mut Src<'_, T>) -> [[Plain; 2]; 2] { [mk_arr_Plain(s), mk_arr_Plain(s)] }
fn sh_arr_arr_Plain<T>(x: [[Plain; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_Plain(y, o) } }
fn mk_arr_pair_Owned_u64<T>(s: &mut Src<'_, T>) -> [(Owned, u64); 2] { [mk_pair_Owned_u64(s), mk_pair_Owned_u64(s)] }
fn sh_arr_pair_Owned_u64<T>(x: [(Owned, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_Owned_u64(y, o) } }
fn mk_pair_arr_Owned_u64<T>(s: &mut Src<'_, T>) -> ([Owned; 2], u64) { (mk_arr_Owned(s), mk_u64(s)) }
fn sh_pair_arr_Owned_u64<T>(x: ([Owned; 2], u64), o: &mut Out<T>) { sh_arr_Owned(x.0, o); sh_u64(x.1, o); }
fn mk_arr_arr_Owned<T>(s: &mut Src<'_, T>) -> [[Owned; 2]; 2] { [mk_arr_Owned(s), mk_arr_Owned(s)] }
fn sh_arr_arr_Owned<T>(x: [[Owned; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_Owned(y, o) } }
fn mk_pair_u64_res_Owned_String<T>(s: &mut Src<'_, T>) -> (u64, Result<Owned, String>) { (mk_u64(s), mk_res_Owned_String(s)) }
fn sh_pair_u64_res_Owned_String<T>(x: (u64, Result<Owned, String>), o: &mut Out<T>) { sh_u64(x.0, o); sh_res_Owned_String(x.1, o); }
fn mk_arr_pair_Enum_u64<T>(s: &mut Src<'_, T>) -> [(Enum, u64); 2] { [mk_pair_Enum_u64(s), mk_pair_Enum_u64(s)] }
fn sh_arr_pair_Enum_u64<T>(x: [(Enum, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_Enum_u64(y, o) } }
fn mk_pair_arr_Enum_u64<T>(s: &mut Src<'_, T>) -> ([Enum; 2], u64) { (mk_arr_Enum(s), mk_u64(s)) }
fn sh_pair_arr_Enum_u64<T>(x: ([Enum; 2], u64), o: &mut Out<T>) { sh_arr_Enum(x.0, o); sh_u64(x.1, o); }
fn mk_arr_arr_Enum<T>(s: &mut Src<'_, T>) -> [[Enum; 2]; 2] { [mk_arr_Enum(s), mk_arr_Enum(s)] }
fn sh_arr_arr_Enum<T>(x: [[Enum; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_Enum(y, o) } }
fn mk_res_arr_Enum_String<T>(s: &mut Src<'_, T>) -> Result<[Enum; 2], String> { if s.some() { Ok(mk_arr_Enum(s)) } else { Err(mk_String(s)) } }
fn sh_res_arr_Enum_String<T>(x: Result<[Enum; 2], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_arr_Enum(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_res_res_Enum_String_String<T>(s: &mut Src<'_, T>) -> Result<Result<Enum, String>, String> { if s.some() { Ok(mk_res_Enum_String(s)) } else { Err(mk_String(s)) } }
fn sh_res_res_Enum_String_String<T>(x: Result<Result<Enum, String>, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_res_Enum_String(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_Copied_String<T>(s: &mut Src<'_, T>) -> Option<Result<Copied, String>> { if s.some() { Some(mk_res_Copied_String(s)) } else { None } }
fn sh_opt_res_Copied_String<T>(x: Option<Result<Copied, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_Copied_String(y, o) } None => o.say("none") } }
fn mk_res_Copied_String<T>(s: &mut Src<'_, T>) -> Result<Copied, String> { if s.some() { Ok(mk_Copied(s)) } else { Err(mk_String(s)) } }
fn sh_res_Copied_String<T>(x: Result<Copied, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_Copied(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_arr_pair_T_u64<T>(s: &mut Src<'_, T>) -> [(T, u64); 2] { [mk_pair_T_u64(s), mk_pair_T_u64(s)] }
fn sh_arr_pair_T_u64<T>(x: [(T, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_T_u64(y, o) } }
fn mk_pair_T_u64<T>(s: &mut Src<'_, T>) -> (T, u64) { (mk_T(s), mk_u64(s)) }
fn sh_pair_T_u64<T>(x: (T, u64), o: &mut Out<T>) { sh_T(x.0, o); sh_u64(x.1, o); }
fn mk_pair_arr_T_u64<T>(s: &mut Src<'_, T>) -> ([T; 2], u64) { (mk_arr_T(s), mk_u64(s)) }
fn sh_pair_arr_T_u64<T>(x: ([T; 2], u64), o: &mut Out<T>) { sh_arr_T(x.0, o); sh_u64(x.1, o); }
fn mk_arr_arr_T<T>(s: &mut Src<'_, T>) -> [[T; 2]; 2] { [mk_arr_T(s), mk_arr_T(s)] }
fn sh_arr_arr_T<T>(x: [[T; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_T(y, o) } }
fn mk_arr_arr_VecT<T>(s: &mut Src<'_, T>) -> [[Vec<T>; 2]; 2] { [mk_arr_VecT(s), mk_arr_VecT(s)] }
fn sh_arr_arr_VecT<T>(x: [[Vec<T>; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_VecT(y, o) } }
fn mk_opt_res_str_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a str, String>> { if s.some() { Some(mk_res_str_String(s)) } else { None } }
fn sh_opt_res_str_String<T>(x: Option<Result<&str, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_str_String(y, o) } None => o.say("none") } }
fn mk_res_str_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a str, String> { if s.some() { Ok(mk_str(s)) } else { Err(mk_String(s)) } }
fn sh_res_str_String<T>(x: Result<&str, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_str(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_SliceU64_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a [u64], String>> { if s.some() { Some(mk_res_SliceU64_String(s)) } else { None } }
fn sh_opt_res_SliceU64_String<T>(x: Option<Result<&[u64], String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_SliceU64_String(y, o) } None => o.say("none") } }
fn mk_res_SliceU64_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a [u64], String> { if s.some() { Ok(mk_SliceU64(s)) } else { Err(mk_String(s)) } }
fn sh_res_SliceU64_String<T>(x: Result<&[u64], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_SliceU64(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_RefT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a T, String>> { if s.some() { Some(mk_res_RefT_String(s)) } else { None } }
fn sh_opt_res_RefT_String<T: Clone>(x: Option<Result<&T, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_RefT_String(y, o) } None => o.say("none") } }
fn mk_res_RefT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a T, String> { if s.some() { Ok(mk_RefT(s)) } else { Err(mk_String(s)) } }
fn sh_res_RefT_String<T: Clone>(x: Result<&T, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_RefT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_SliceT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a [T], String>> { if s.some() { Some(mk_res_SliceT_String(s)) } else { None } }
fn sh_opt_res_SliceT_String<T: Clone>(x: Option<Result<&[T], String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_SliceT_String(y, o) } None => o.say("none") } }
fn mk_res_SliceT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a [T], String> { if s.some() { Ok(mk_SliceT(s)) } else { Err(mk_String(s)) } }
fn sh_res_SliceT_String<T: Clone>(x: Result<&[T], String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_SliceT(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_RefObj_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a Obj, String>> { if s.some() { Some(mk_res_RefObj_String(s)) } else { None } }
fn sh_opt_res_RefObj_String<T>(x: Option<Result<&Obj, String>>, o: &mut Out<T>) { match x { Some(y) => { o.say("some"); sh_res_RefObj_String(y, o) } None => o.say("none") } }
fn mk_res_RefObj_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a Obj, String> { if s.some() { Ok(mk_RefObj(s)) } else { Err(mk_String(s)) } }
fn sh_res_RefObj_String<T>(x: Result<&Obj, String>, o: &mut Out<T>) { match x { Ok(y) => { o.say("ok"); sh_RefObj(y, o) } Err(y) => { o.say("err"); sh_String(y, o) } } }
fn mk_opt_res_MutT_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a mut T, String>> { if s.some() { Some(mk_res_MutT_String(s)) } else { None } }
fn mk_res_MutT_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a mut T, String> { if s.some() { Ok(mk_MutT(s)) } else { Err(mk_String(s)) } }
fn mk_opt_res_MutObj_String<'a, T>(s: &mut Src<'a, T>) -> Option<Result<&'a mut Obj, String>> { if s.some() { Some(mk_res_MutObj_String(s)) } else { None } }
fn mk_res_MutObj_String<'a, T>(s: &mut Src<'a, T>) -> Result<&'a mut Obj, String> { if s.some() { Ok(mk_MutObj(s)) } else { Err(mk_String(s)) } }
fn mk_pair_Owned_T<T>(s: &mut Src<'_, T>) -> (Owned, T) { (mk_Owned(s), mk_T(s)) }
fn sh_pair_Owned_T<T>(x: (Owned, T), o: &mut Out<T>) { sh_Owned(x.0, o); sh_T(x.1, o); }
fn mk_pair_Enum_Obj<T>(s: &mut Src<'_, T>) -> (Enum, Obj) { (mk_Enum(s), mk_Obj(s)) }
fn sh_pair_Enum_Obj<T>(x: (Enum, Obj), o: &mut Out<T>) { sh_Enum(x.0, o); sh_Obj(x.1, o); }
fn mk_pair_T_VecT<T>(s: &mut Src<'_, T>) -> (T, Vec<T>) { (mk_T(s), mk_VecT(s)) }
fn sh_pair_T_VecT<T>(x: (T, Vec<T>), o: &mut Out<T>) { sh_T(x.0, o); sh_VecT(x.1, o); }
fn mk_pair_VecT_Shelf<T>(s: &mut Src<'_, T>) -> (Vec<T>, Shelf<T>) { (mk_VecT(s), mk_Shelf(s)) }
fn sh_pair_VecT_Shelf<T>(x: (Vec<T>, Shelf<T>), o: &mut Out<T>) { sh_VecT(x.0, o); sh_Shelf(x.1, o); }
fn mk_pair_VecT_str<'a, T>(s: &mut Src<'a, T>) -> (Vec<T>, &'a str) { (mk_VecT(s), mk_str(s)) }
fn sh_pair_VecT_str<T>(x: (Vec<T>, &str), o: &mut Out<T>) { sh_VecT(x.0, o); sh_str(x.1, o); }
fn mk_pair_SliceU64_SliceT<'a, T>(s: &mut Src<'a, T>) -> (&'a [u64], &'a [T]) { (mk_SliceU64(s), mk_SliceT(s)) }
fn sh_pair_SliceU64_SliceT<T: Clone>(x: (&[u64], &[T]), o: &mut Out<T>) { sh_SliceU64(x.0, o); sh_SliceT(x.1, o); }
fn mk_pair_RefT_SliceT<'a, T>(s: &mut Src<'a, T>) -> (&'a T, &'a [T]) { (mk_RefT(s), mk_SliceT(s)) }
fn sh_pair_RefT_SliceT<T: Clone>(x: (&T, &[T]), o: &mut Out<T>) { sh_RefT(x.0, o); sh_SliceT(x.1, o); }
fn mk_vec_String<T>(s: &mut Src<'_, T>) -> Vec<String> { (0..s.count()).map(|_| mk_String(s)).collect() }
fn sh_vec_String<T>(x: Vec<String>, o: &mut Out<T>) { o.say(x.len()); for y in x { sh_String(y, o) } }
fn mk_box_String<T>(s: &mut Src<'_, T>) -> Box<String> { Box::new(mk_String(s)) }
fn sh_box_String<T>(x: Box<String>, o: &mut Out<T>) { sh_String(*x, o); }
fn mk_arr_pair_u64_u64<T>(s: &mut Src<'_, T>) -> [(u64, u64); 2] { [mk_pair_u64_u64(s), mk_pair_u64_u64(s)] }
fn sh_arr_pair_u64_u64<T>(x: [(u64, u64); 2], o: &mut Out<T>) { for y in x { sh_pair_u64_u64(y, o) } }
fn mk_pair_arr_u64_u64<T>(s: &mut Src<'_, T>) -> ([u64; 2], u64) { (mk_arr_u64(s), mk_u64(s)) }
fn sh_pair_arr_u64_u64<T>(x: ([u64; 2], u64), o: &mut Out<T>) { sh_arr_u64(x.0, o); sh_u64(x.1, o); }
fn mk_arr_arr_u64<T>(s: &mut Src<'_, T>) -> [[u64; 2]; 2] { [mk_arr_u64(s), mk_arr_u64(s)] }
fn sh_arr_arr_u64<T>(x: [[u64; 2]; 2], o: &mut Out<T>) { for y in x { sh_arr_u64(y, o) } }

#[blood::visible]
pub fn both_pair_u64_u64(seed: u64, pattern: u64, f: impl Fn((u64, u64)) -> (u64, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_u64(s)); let mut o = Out::<()>::new(); sh_pair_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_res_u64_String(seed: u64, pattern: u64, f: impl FnOnce(Result<u64, String>) -> Result<u64, String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_u64_String(s)); let mut o = Out::<()>::new(); sh_res_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_bool_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut((bool, u64)) -> (bool, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_pair_u64_bool(seed: u64, pattern: u64, mut f: impl FnMut(&mut (u64, bool)) -> (u64, bool)) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_u64_bool(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_u64_bool(x, &mut o); sh_pair_u64_bool(y, &mut o); o.text }

#[blood::visible]
pub fn param_res_bool_String(x: Result<bool, String>, sent: u64) -> String { assert_eq!(sent, 4242); let mut o = Out::<()>::new(); sh_res_bool_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_char_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut (char, u64)) -> (char, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_char_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_char_u64(x, &mut o); sh_pair_char_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_pair_u64_char(x: (u64, char), some: u64) -> String { assert_eq!(some, 4242); let mut o = Out::<()>::new(); sh_pair_u64_char(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_res_char_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<char, String>) -> Result<char, String> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_res_char_String(s)); let mut o = Out::<()>::new(); sh_res_char_String(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_f64_u64(seed: u64, pattern: u64) -> (f64, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_f64_u64(s) }

#[blood::visible]
pub fn fallible_pair_u64_f64(seed: u64, pattern: u64) -> Result<(u64, f64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_u64_f64(s)) }

#[blood::visible]
pub fn arg_res_f64_String(seed: u64, pattern: u64, f: impl Fn(Result<f64, String>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_f64_String(s)) }

#[blood::visible]
pub fn arg_pair_unit_u64(seed: u64, pattern: u64, f: impl FnOnce(((), u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_unit_u64(s)) }

#[blood::visible]
pub fn arg_changed_pair_u64_unit(seed: u64, pattern: u64, mut f: impl FnMut(&mut (u64, ())) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_u64_unit(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_u64_unit(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn fallible_res_unit_String(seed: u64, pattern: u64) -> Result<Result<(), String>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_res_unit_String(s)) }

#[blood::visible]
pub fn answer_pair_Ordering_u64(f: impl Fn() -> (std::cmp::Ordering, u64)) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_pair_u64_Ordering(f: impl Fn() -> Result<(u64, std::cmp::Ordering), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_u64_Ordering(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_res_Ordering_String(mut f: Box<dyn FnMut() -> Result<std::cmp::Ordering, String> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_Ordering_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_pair_Duration_u64(mut f: impl FnMut() -> Result<u64, (std::time::Duration, u64)>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_pair_u64_Duration(seed: u64, pattern: u64, mut f: Box<dyn FnMut((u64, std::time::Duration)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_u64_Duration(s)) }

#[blood::visible]
pub fn answer_res_Duration_String(f: impl FnOnce() -> Result<std::time::Duration, String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_Duration_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_String_u64(x: (String, u64), some: u64) -> String { assert_eq!(some, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_String_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_u64_String(x: (u64, String), error: u64) -> String { assert_eq!(error, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_u64_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_pair_VecU64_u64(mut f: Box<dyn FnMut() -> (Vec<u64>, u64) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_u64_VecU64(seed: u64, pattern: u64) -> (u64, Vec<u64>) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_u64_VecU64(s) }

#[blood::visible]
pub fn answer_ok_res_VecU64_String(mut f: impl FnMut() -> Result<Result<Vec<u64>, String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_VecU64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn started_pair_VecString_u64(seed: u64, pattern: u64) -> (Vec<String>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_VecString_u64(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_u64_VecString = std::collections::VecDeque<(u64, Vec<String>)>;

#[blood::visible]
pub fn answer_err_res_VecString_String(mut f: impl FnMut() -> Result<u64, Result<Vec<String>, String>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_res_VecString_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_res_Plain_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<Plain, String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_Plain_String(s)) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_res_Owned_String = std::collections::VecDeque<Result<Owned, String>>;

#[blood::visible]
pub fn both_opt_opt_u64(seed: u64, pattern: u64, f: impl FnOnce(Option<Option<u64>>) -> Option<Option<u64>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_opt_u64(s)); let mut o = Out::<()>::new(); sh_opt_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_arr_opt_u64(seed: u64, pattern: u64, f: Box<dyn Fn([Option<u64>; 2]) -> [Option<u64>; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_opt_u64(s)); let mut o = Out::<()>::new(); sh_arr_opt_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_opt_arr_u64(seed: u64, pattern: u64, f: impl Fn(Option<[u64; 2]>) -> Option<[u64; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_arr_u64(s)); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); o.text }

#[blood::visible]
pub fn param_opt_vec_u64(x: Option<Vec<u64>>, to: u64) -> String { assert_eq!(to, 4242); let mut o = Out::<()>::new(); sh_opt_vec_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_opt_box_u64(seed: u64, pattern: u64) -> Option<Box<u64>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_box_u64(s) }

#[blood::visible]
pub async fn awaited_opt_res_u64_String(seed: u64, pattern: u64) -> Option<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_u64_String(s) }

#[blood::visible]
pub fn result_arr_res_u64_String(seed: u64, pattern: u64) -> [Result<u64, String>; 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_res_u64_String(s) }

#[blood::visible]
pub async fn started_vec_res_u64_String(seed: u64, pattern: u64) -> Vec<Result<u64, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_vec_res_u64_String(s) }

#[blood::visible]
pub fn kept_changed_opt_opt_bool(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Option<Option<bool>>) -> Option<Option<bool>> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_opt_bool(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_opt_bool(x, &mut o); sh_opt_opt_bool(y, &mut o); o.text }

#[blood::visible]
pub fn fallible_pair_opt_bool_u64(seed: u64, pattern: u64) -> Result<(Option<bool>, u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_opt_bool_u64(s)) }

#[blood::visible]
pub fn arg_pair_u64_opt_bool(seed: u64, pattern: u64, f: impl FnOnce((u64, Option<bool>)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_u64_opt_bool(s)) }

#[blood::visible]
pub fn arg_changed_arr_opt_bool(seed: u64, pattern: u64, mut f: impl FnMut(&mut [Option<bool>; 2]) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_opt_bool(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_arr_opt_bool(f: impl Fn() -> [Option<bool>; 2]) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_arr_opt_bool(mut f: impl FnMut() -> Result<[Option<bool>; 2], String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_arr_opt_bool(f: impl FnOnce() -> Result<u64, [Option<bool>; 2]>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_arr_opt_bool(seed: u64, pattern: u64, f: Box<dyn Fn([Option<bool>; 2]) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_opt_bool(s)) }

#[blood::visible]
pub fn kept_answer_arr_opt_bool(mut f: Box<dyn FnMut() -> [Option<bool>; 2] + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_arr_opt_bool(x: [Option<bool>; 2], element: u64) -> String { assert_eq!(element, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_arr_opt_bool(x: [Option<bool>; 2], error: u64) -> String { assert_eq!(error, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_opt_bool(x, &mut o); o.text }

#[blood::visible]
pub async fn started_arr_opt_bool(seed: u64, pattern: u64) -> [Option<bool>; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_opt_bool(s) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_arr_opt_bool = std::collections::VecDeque<[Option<bool>; 2]>;

#[blood::visible]
pub async fn awaited_arr_pair_bool_u64(seed: u64, pattern: u64) -> [(bool, u64); 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_pair_bool_u64(s) }

#[blood::visible]
pub fn changed_both_opt_arr_bool(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<[bool; 2]>) -> Option<[bool; 2]>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_arr_bool(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_arr_bool(x, &mut o); sh_opt_arr_bool(y, &mut o); o.text }

#[blood::visible]
pub fn both_pair_vec_bool_u64(seed: u64, pattern: u64, f: impl Fn((Vec<bool>, u64)) -> (Vec<bool>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_vec_bool_u64(s)); let mut o = Out::<()>::new(); sh_pair_vec_bool_u64(x, &mut o); o.text }

#[blood::visible]
pub fn param_arr_box_bool(x: [Box<bool>; 2], boxed: u64) -> String { assert_eq!(boxed, 4242); let mut o = Out::<()>::new(); sh_arr_box_bool(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_arr_opt_char(seed: u64, pattern: u64) -> Result<[Option<char>; 2], String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_arr_opt_char(s)) }

#[blood::visible]
pub fn arg_opt_arr_char(seed: u64, pattern: u64, f: impl Fn(Option<[char; 2]>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_arr_char(s)) }

#[blood::visible]
pub fn result_pair_u64_vec_char(seed: u64, pattern: u64) -> (u64, Vec<char>) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_u64_vec_char(s) }

#[blood::visible]
pub fn answer_box_vec_char(f: impl FnOnce() -> Box<Vec<char>>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_box_vec_char(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_res_vec_char_String(x: Result<Vec<char>, String>, i: u64) -> String { assert_eq!(i, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_vec_char_String(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_box_char_u64(seed: u64, pattern: u64, mut f: impl FnMut((Box<char>, u64)) -> (Box<char>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_box_char_u64(s)); let mut o = Out::<()>::new(); sh_pair_box_char_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_vec_box_char(f: impl Fn() -> Result<Vec<Box<char>>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_vec_box_char(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_res_box_char_String(x: Result<Box<char>, String>, value: u64) -> String { assert_eq!(value, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_box_char_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_arr_opt_f64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [Option<f64>; 2]) -> [Option<f64>; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_opt_f64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_opt_f64(x, &mut o); sh_arr_opt_f64(y, &mut o); o.text }

#[blood::visible]
pub fn both_pair_arr_f64_u64(seed: u64, pattern: u64, f: impl FnOnce(([f64; 2], u64)) -> ([f64; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_arr_f64_u64(s)); let mut o = Out::<()>::new(); sh_pair_arr_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_arr_vec_f64(seed: u64, pattern: u64, f: Box<dyn Fn([Vec<f64>; 2]) -> [Vec<f64>; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_vec_f64(s)); let mut o = Out::<()>::new(); sh_arr_vec_f64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_pair_u64_box_f64(f: impl FnOnce() -> Result<u64, (u64, Box<f64>)>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_u64_box_f64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_vec_opt_unit(mut f: impl FnMut() -> Result<u64, Vec<Option<()>>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_vec_opt_unit(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_u64_arr_unit(seed: u64, pattern: u64, mut f: Box<dyn FnMut((u64, [(); 2])) -> (u64, [(); 2]) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_arr_unit(s)); let mut o = Out::<()>::new(); sh_pair_u64_arr_unit(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_vec_vec_unit(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Vec<Vec<()>>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_vec_vec_unit(s)) }

#[blood::visible]
pub fn kept_answer_vec_box_unit(mut f: Box<dyn FnMut() -> Vec<Box<()>> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_vec_box_unit(x, &mut o); o.text }

#[blood::visible]
pub fn both_arr_arr_Ordering(seed: u64, pattern: u64, mut f: impl FnMut([[std::cmp::Ordering; 2]; 2]) -> [[std::cmp::Ordering; 2]; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_arr_Ordering(s)); let mut o = Out::<()>::new(); sh_arr_arr_Ordering(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_box_opt_Duration(seed: u64, pattern: u64, f: Box<dyn FnOnce(Box<Option<std::time::Duration>>) -> Box<Option<std::time::Duration>> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_opt_Duration(s)); let mut o = Out::<()>::new(); sh_box_opt_Duration(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_vec_arr_Duration(seed: u64, pattern: u64) -> Result<Vec<[std::time::Duration; 2]>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_vec_arr_Duration(s)) }

#[blood::visible]
pub fn arg_box_vec_Duration(seed: u64, pattern: u64, f: impl FnOnce(Box<Vec<std::time::Duration>>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_box_vec_Duration(s)) }

#[blood::visible]
pub async fn awaited_vec_box_Duration(seed: u64, pattern: u64) -> Vec<Box<std::time::Duration>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_vec_box_Duration(s) }

#[blood::visible]
pub fn fallible_box_arr_VecU64(seed: u64, pattern: u64) -> Result<Box<[Vec<u64>; 2]>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_box_arr_VecU64(s)) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_box_vec_VecU64 = std::collections::VecDeque<Box<Vec<Vec<u64>>>>;

#[blood::visible]
pub fn kept_arg_box_box_VecU64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Box<Box<Vec<u64>>>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_box_box_VecU64(s)) }

#[blood::visible]
pub fn both_opt_pair_Plain_u64(seed: u64, pattern: u64, mut f: impl FnMut(Option<(Plain, u64)>) -> Option<(Plain, u64)>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_pair_Plain_u64(s)); let mut o = Out::<()>::new(); sh_opt_pair_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_pair_pair_u64_Plain_u64(seed: u64, pattern: u64, f: Box<dyn Fn(((u64, Plain), u64)) -> ((u64, Plain), u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_pair_u64_Plain_u64(s)); let mut o = Out::<()>::new(); sh_pair_pair_u64_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_pair_u64_pair_Owned_u64(seed: u64, pattern: u64, mut f: impl FnMut((u64, (Owned, u64))) -> (u64, (Owned, u64))) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_u64_pair_Owned_u64(s)); let mut o = Out::<()>::new(); sh_pair_u64_pair_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_vec_pair_u64_Owned(x: Vec<(u64, Owned)>, held0: u64) -> String { assert_eq!(held0, 4242); turn().await; let mut o = Out::<()>::new(); sh_vec_pair_u64_Owned(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_box_pair_Enum_u64(x: Box<(Enum, u64)>, need: u64) -> String { assert_eq!(need, 4242); turn().await; let mut o = Out::<()>::new(); sh_box_pair_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn started_box_res_Enum_String(seed: u64, pattern: u64) -> Box<Result<Enum, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_box_res_Enum_String(s) }

#[blood::visible]
pub fn result_pair_Copied_Enum(seed: u64, pattern: u64) -> (Copied, Enum) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_Copied_Enum(s) }

#[blood::visible]
pub fn fallible_pair_Obj_Copied(seed: u64, pattern: u64) -> Result<(Obj, Copied), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_Obj_Copied(s)) }

#[blood::visible]
pub fn result_pair_T_Obj<T>(seed: u64, pattern: u64, values: Vec<T>) -> (T, Obj) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_T_Obj(s) }

#[blood::visible]
pub fn both_pair_VecT_T<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce((Vec<T>, T)) -> (Vec<T>, T)) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_pair_VecT_T(s)); let mut o = Out::new(); sh_pair_VecT_T(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn result_pair_Shelf_VecT<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Shelf<T>, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_Shelf_VecT(s) }

#[blood::visible]
pub fn fallible_pair_str_Shelf<'a, T: 'a>(seed: u64, pattern: u64, values: Vec<T>, owner: &'a Obj) -> Result<(&'a str, Shelf<T>), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_pair_str_Shelf(s)) }

#[blood::visible]
pub fn result_pair_SliceU64_str<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> (&'a [u64], &'a str) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_SliceU64_str(s) }

#[blood::visible]
pub fn fallible_pair_RefT_SliceU64<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<(&'a T, &'a [u64]), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Ok(mk_pair_RefT_SliceU64(s)) }

#[blood::visible]
pub fn result_pair_SliceT_RefT<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> (&'a [T], &'a T) { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_pair_SliceT_RefT(s) }

#[blood::visible]
pub fn fallible_pair_RefObj_SliceT<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Result<(&'a Obj, &'a [T]), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; Ok(mk_pair_RefObj_SliceT(s)) }

#[blood::visible]
pub fn result_pair_MutT_RefObj<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> (&'a mut T, &'a Obj) { let s = &mut Src::new(seed, pattern); s.changed = shelf.0.iter_mut().map(Some).collect(); mk_pair_MutT_RefObj(s) }

#[blood::visible]
pub fn change_vec_T<T>(x: &mut Vec<T>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_vec_T(s)); let mut o = Out::new(); sh_vec_T(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_opt_opt_Ordering(seed: u64, pattern: u64, f: Box<dyn FnOnce(Option<Option<std::cmp::Ordering>>) -> Option<Option<std::cmp::Ordering>> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_opt_Ordering(s)); let mut o = Out::<()>::new(); sh_opt_opt_Ordering(x, &mut o); o.text }

#[blood::visible]
pub fn param_opt_opt_VecU64(x: Option<Option<Vec<u64>>>, to: u64) -> String { assert_eq!(to, 4242); let mut o = Out::<()>::new(); sh_opt_opt_VecU64(x, &mut o); o.text }

#[blood::visible]
pub fn result_opt_opt_VecString(seed: u64, pattern: u64) -> Option<Option<Vec<String>>> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_opt_VecString(s) }

#[blood::visible]
pub fn kept_both_opt_arr_VecString(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Option<[Vec<String>; 2]>) -> Option<[Vec<String>; 2]> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_arr_VecString(s)); let mut o = Out::<()>::new(); sh_opt_arr_VecString(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_opt_opt_Plain(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<Option<Plain>>) -> Option<Option<Plain>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_opt_Plain(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_opt_Plain(x, &mut o); sh_opt_opt_Plain(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_opt_arr_Plain(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Option<[Plain; 2]>) -> Option<[Plain; 2]> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_arr_Plain(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_arr_Plain(x, &mut o); sh_opt_arr_Plain(y, &mut o); o.text }

#[blood::visible]
pub fn fallible_opt_opt_Owned(seed: u64, pattern: u64) -> Result<Option<Option<Owned>>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_opt_opt_Owned(s)) }

#[blood::visible]
pub fn param_opt_arr_Owned(x: Option<[Owned; 2]>, boxed: u64) -> String { assert_eq!(boxed, 4242); let mut o = Out::<()>::new(); sh_opt_arr_Owned(x, &mut o); o.text }

#[blood::visible]
pub fn arg_opt_opt_Enum(seed: u64, pattern: u64, f: impl FnOnce(Option<Option<Enum>>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_opt_Enum(s)) }

#[blood::visible]
pub fn fallible_opt_arr_Enum(seed: u64, pattern: u64) -> Result<Option<[Enum; 2]>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_opt_arr_Enum(s)) }

#[blood::visible]
pub async fn awaited_opt_opt_Copied(seed: u64, pattern: u64) -> Option<Option<Copied>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_opt_Copied(s) }

#[blood::visible]
pub async fn started_opt_opt_Obj(seed: u64, pattern: u64) -> Option<Option<Obj>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_opt_Obj(s) }

#[blood::visible]
pub fn answer_opt_opt_T<T>(mut f: impl FnMut() -> Option<Option<T>>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_opt_opt_T(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_opt_arr_T<T>(f: impl FnOnce() -> Result<Option<[T; 2]>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_opt_arr_T(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_ok_opt_opt_VecT<T>(mut f: impl FnMut() -> Result<Option<Option<Vec<T>>>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_opt_opt_VecT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_opt_arr_VecT<T>(f: impl Fn() -> Option<[Vec<T>; 2]>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_opt_arr_VecT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_opt_Shelf_u64<T>(seed: u64, pattern: u64, values: Vec<T>) -> (Option<Shelf<T>>, u64) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_opt_Shelf_u64(s) }

#[blood::visible]
pub fn kept_arg_opt_opt_str(seed: u64, pattern: u64, f: Box<dyn Fn(Option<Option<&str>>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_opt_str(s)) }

#[blood::visible]
pub fn kept_arg_pair_opt_SliceU64_u64(seed: u64, pattern: u64, f: Box<dyn Fn((Option<&[u64]>, u64)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_opt_SliceU64_u64(s)) }

#[blood::visible]
pub fn fallible_opt_pair_u64_MutT<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Result<Option<(u64, &'a mut T)>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.changed = shelf.0.iter_mut().map(Some).collect(); Ok(mk_opt_pair_u64_MutT(s)) }

#[blood::visible]
pub fn both_vec_VecString(seed: u64, pattern: u64, mut f: impl FnMut(Vec<Vec<String>>) -> Vec<Vec<String>>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_VecString(s)); let mut o = Out::<()>::new(); sh_vec_VecString(x, &mut o); o.text }

#[blood::visible]
pub fn param_box_VecString(x: Box<Vec<String>>, lent: u64) -> String { assert_eq!(lent, 4242); let mut o = Out::<()>::new(); sh_box_VecString(x, &mut o); o.text }

#[blood::visible]
pub fn param_vec_Plain(x: Vec<Plain>, room: u64) -> String { assert_eq!(room, 4242); let mut o = Out::<()>::new(); sh_vec_Plain(x, &mut o); o.text }

#[blood::visible]
pub fn result_box_Plain(seed: u64, pattern: u64) -> Box<Plain> { let s = &mut Src::<()>::new(seed, pattern); mk_box_Plain(s) }

#[blood::visible]
pub fn kept_both_vec_Owned(seed: u64, pattern: u64, f: Box<dyn Fn(Vec<Owned>) -> Vec<Owned> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_Owned(s)); let mut o = Out::<()>::new(); sh_vec_Owned(x, &mut o); o.text }

#[blood::visible]
pub fn result_box_Owned(seed: u64, pattern: u64) -> Box<Owned> { let s = &mut Src::<()>::new(seed, pattern); mk_box_Owned(s) }

#[blood::visible]
pub fn both_vec_Enum(seed: u64, pattern: u64, mut f: impl FnMut(Vec<Enum>) -> Vec<Enum>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_Enum(s)); let mut o = Out::<()>::new(); sh_vec_Enum(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_box_Enum(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Box<Enum>) -> Box<Enum> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_Enum(s)); let mut o = Out::<()>::new(); sh_box_Enum(x, &mut o); o.text }

#[blood::visible]
pub fn answer_res_Obj_String(f: impl Fn() -> Result<Obj, String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_Obj_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_res_T_String<T: Send + 'static>(f: Box<dyn Fn() -> Result<T, String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_T_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_answer_res_VecT_String<T: Send + 'static>(f: Box<dyn FnOnce() -> Result<Vec<T>, String> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_VecT_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_res_Shelf_String<T>(f: impl Fn() -> Result<Shelf<T>, String>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_res_Shelf_String(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn arg_opt_RefT<T>(seed: u64, pattern: u64, shelf: &Shelf<T>, f: impl FnOnce(Option<&T>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_opt_RefT(s)) }

#[blood::visible]
pub fn param_opt_SliceT<T: Clone>(x: Option<&[T]>, sent: u64) -> (String, Vec<T>) { assert_eq!(sent, 4242); let mut o = Out::new(); sh_opt_SliceT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_opt_RefObj(x: Option<&Obj>, parts: u64) -> String { assert_eq!(parts, 4242); let mut o = Out::<()>::new(); sh_opt_RefObj(x, &mut o); o.text }

#[blood::visible]
pub fn arg_opt_MutT<T>(seed: u64, pattern: u64, shelf: &mut Shelf<T>, mut f: impl FnMut(Option<&mut T>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.changed = shelf.0.iter_mut().map(Some).collect(); f(mk_opt_MutT(s)) }

#[blood::visible]
pub fn result_opt_MutObj<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Option<&'a mut Obj> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_MutObj(s) }

#[blood::visible]
pub fn result_pair_opt_bool_u64(seed: u64, pattern: u64) -> (Option<bool>, u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_bool_u64(s) }

#[blood::visible]
pub fn arg_changed_opt_opt_char(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<Option<char>>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_opt_char(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_opt_opt_char(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_err_opt_opt_char(mut f: impl FnMut() -> Result<u64, Option<Option<char>>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_opt_opt_char(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_opt_opt_char(f: Box<dyn Fn() -> Option<Option<char>> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_opt_char(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_opt_opt_char = std::collections::VecDeque<Option<Option<char>>>;

#[blood::visible]
pub fn changed_both_pair_opt_char_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut (Option<char>, u64)) -> (Option<char>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_opt_char_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_opt_char_u64(x, &mut o); sh_pair_opt_char_u64(y, &mut o); o.text }

#[blood::visible]
pub async fn started_pair_opt_char_u64(seed: u64, pattern: u64) -> (Option<char>, u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_opt_char_u64(s) }

#[blood::visible]
pub async fn awaited_arr_opt_char(seed: u64, pattern: u64) -> [Option<char>; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_opt_char(s) }

#[blood::visible]
pub fn kept_arg_res_opt_char_String(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Result<Option<char>, String>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_res_opt_char_String(s)) }

#[blood::visible]
pub async fn param_awaited_opt_opt_f64(x: Option<Option<f64>>, to: u64) -> String { assert_eq!(to, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_opt_f64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_opt_opt_f64(x: Option<Option<f64>>, token: u64) -> String { assert_eq!(token, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_opt_f64(x, &mut o); o.text }

#[blood::visible]
pub fn param_pair_opt_f64_u64(x: (Option<f64>, u64), a1: u64) -> String { assert_eq!(a1, 4242); let mut o = Out::<()>::new(); sh_pair_opt_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_pair_opt_f64_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut (Option<f64>, u64)) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_opt_f64_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_opt_f64_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_pair_opt_f64_u64(f: impl Fn() -> (Option<f64>, u64)) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_opt_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_pair_opt_f64_u64(mut f: impl FnMut() -> Result<(Option<f64>, u64), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_opt_f64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_pair_opt_f64_u64(mut f: Box<dyn FnMut() -> (Option<f64>, u64) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_opt_f64_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_opt_f64_u64 = std::collections::VecDeque<(Option<f64>, u64)>;

#[blood::visible]
pub fn changed_both_arr_opt_f64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [Option<f64>; 2]) -> [Option<f64>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_opt_f64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_opt_f64(x, &mut o); sh_arr_opt_f64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_opt_pair_f64_u64(seed: u64, pattern: u64, f: Box<dyn Fn(Option<(f64, u64)>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_pair_f64_u64(s)) }

#[blood::visible]
pub async fn awaited_opt_pair_f64_u64(seed: u64, pattern: u64) -> Option<(f64, u64)> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_pair_f64_u64(s) }

#[blood::visible]
pub async fn started_opt_pair_f64_u64(seed: u64, pattern: u64) -> Option<(f64, u64)> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_pair_f64_u64(s) }

#[blood::visible]
pub fn both_pair_opt_unit_u64(seed: u64, pattern: u64, mut f: impl FnMut((Option<()>, u64)) -> (Option<()>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_unit_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_opt_unit_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut (Option<()>, u64)) -> (Option<()>, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_opt_unit_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_opt_unit_u64(x, &mut o); sh_pair_opt_unit_u64(y, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_opt_unit_u64(x: (Option<()>, u64), size: u64) -> String { assert_eq!(size, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_opt_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_opt_unit_u64(x: (Option<()>, u64), sizes: u64) -> String { assert_eq!(sizes, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_opt_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn param_arr_opt_unit(x: [Option<()>; 2], i: u64) -> String { assert_eq!(i, 4242); let mut o = Out::<()>::new(); sh_arr_opt_unit(x, &mut o); o.text }

#[blood::visible]
pub fn result_arr_opt_unit(seed: u64, pattern: u64) -> [Option<()>; 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_opt_unit(s) }

#[blood::visible]
pub fn changed_both_opt_pair_unit_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<((), u64)>) -> Option<((), u64)>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_pair_unit_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_pair_unit_u64(x, &mut o); sh_opt_pair_unit_u64(y, &mut o); o.text }

#[blood::visible]
pub fn answer_opt_pair_unit_u64(f: impl FnOnce() -> Option<((), u64)>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_pair_unit_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_opt_pair_unit_u64(f: impl Fn() -> Result<Option<((), u64)>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_opt_pair_unit_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_opt_pair_unit_u64 = std::collections::VecDeque<Option<((), u64)>>;

#[blood::visible]
pub async fn awaited_pair_pair_unit_u64_u64(seed: u64, pattern: u64) -> (((), u64), u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_pair_unit_u64_u64(s) }

#[blood::visible]
pub async fn started_pair_pair_unit_u64_u64(seed: u64, pattern: u64) -> (((), u64), u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_pair_unit_u64_u64(s) }

#[blood::visible]
pub fn answer_err_pair_opt_Ordering_u64(f: impl Fn() -> Result<u64, (Option<std::cmp::Ordering>, u64)>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_opt_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn arg_arr_opt_Ordering(seed: u64, pattern: u64, f: impl Fn([Option<std::cmp::Ordering>; 2]) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_opt_Ordering(s)) }

#[blood::visible]
pub fn kept_changed_opt_pair_Ordering_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Option<(std::cmp::Ordering, u64)>) -> Option<(std::cmp::Ordering, u64)> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_pair_Ordering_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_opt_pair_Ordering_u64(x, &mut o); sh_opt_pair_Ordering_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_opt_pair_Ordering_u64(x: Option<(std::cmp::Ordering, u64)>, given0: u64) -> String { assert_eq!(given0, 4242); let mut o = Out::<()>::new(); sh_opt_pair_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_opt_pair_Ordering_u64(seed: u64, pattern: u64) -> Option<(std::cmp::Ordering, u64)> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_pair_Ordering_u64(s) }

#[blood::visible]
pub fn arg_changed_opt_pair_Ordering_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<(std::cmp::Ordering, u64)>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_pair_Ordering_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_opt_pair_Ordering_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub async fn param_awaited_opt_pair_Ordering_u64(x: Option<(std::cmp::Ordering, u64)>, n: u64) -> String { assert_eq!(n, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_pair_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_opt_pair_Ordering_u64(x: Option<(std::cmp::Ordering, u64)>, need: u64) -> String { assert_eq!(need, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_pair_Ordering_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_pair_pair_Ordering_u64_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut ((std::cmp::Ordering, u64), u64)) -> ((std::cmp::Ordering, u64), u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_pair_Ordering_u64_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_pair_Ordering_u64_u64(x, &mut o); sh_pair_pair_Ordering_u64_u64(y, &mut o); o.text }

#[blood::visible]
pub fn fallible_pair_pair_Ordering_u64_u64(seed: u64, pattern: u64) -> Result<((std::cmp::Ordering, u64), u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_pair_Ordering_u64_u64(s)) }

#[blood::visible]
pub fn kept_arg_pair_pair_Ordering_u64_u64(seed: u64, pattern: u64, f: Box<dyn Fn(((std::cmp::Ordering, u64), u64)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_pair_Ordering_u64_u64(s)) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_pair_Ordering_u64_u64 = std::collections::VecDeque<((std::cmp::Ordering, u64), u64)>;

#[blood::visible]
pub async fn started_arr_pair_Ordering_u64(seed: u64, pattern: u64) -> [(std::cmp::Ordering, u64); 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_pair_Ordering_u64(s) }

#[blood::visible]
pub async fn awaited_opt_arr_Ordering(seed: u64, pattern: u64) -> Option<[std::cmp::Ordering; 2]> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_arr_Ordering(s) }

#[blood::visible]
pub fn both_arr_opt_Duration(seed: u64, pattern: u64, f: impl Fn([Option<std::time::Duration>; 2]) -> [Option<std::time::Duration>; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_opt_Duration(s)); let mut o = Out::<()>::new(); sh_arr_opt_Duration(x, &mut o); o.text }

#[blood::visible]
pub fn kept_answer_opt_pair_Duration_u64(mut f: Box<dyn FnMut() -> Option<(std::time::Duration, u64)> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_pair_Duration_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_pair_Duration_u64_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut ((std::time::Duration, u64), u64)) -> ((std::time::Duration, u64), u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_pair_Duration_u64_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_pair_Duration_u64_u64(x, &mut o); sh_pair_pair_Duration_u64_u64(y, &mut o); o.text }

#[blood::visible]
pub fn param_pair_pair_Duration_u64_u64(x: ((std::time::Duration, u64), u64), x_words: u64) -> String { assert_eq!(x_words, 4242); let mut o = Out::<()>::new(); sh_pair_pair_Duration_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_pair_pair_Duration_u64_u64(seed: u64, pattern: u64) -> ((std::time::Duration, u64), u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_pair_Duration_u64_u64(s) }

#[blood::visible]
pub fn arg_changed_pair_pair_Duration_u64_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut ((std::time::Duration, u64), u64)) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_pair_Duration_u64_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_pair_Duration_u64_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn answer_ok_pair_pair_Duration_u64_u64(f: impl Fn() -> Result<((std::time::Duration, u64), u64), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_pair_Duration_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_pair_pair_Duration_u64_u64(x: ((std::time::Duration, u64), u64), held: u64) -> String { assert_eq!(held, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_pair_Duration_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_pair_Duration_u64_u64(x: ((std::time::Duration, u64), u64), held0: u64) -> String { assert_eq!(held0, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_pair_Duration_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn changed_both_arr_pair_Duration_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [(std::time::Duration, u64); 2]) -> [(std::time::Duration, u64); 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_pair_Duration_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_pair_Duration_u64(x, &mut o); sh_arr_pair_Duration_u64(y, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_arr_pair_Duration_u64 = std::collections::VecDeque<[(std::time::Duration, u64); 2]>;

#[blood::visible]
pub async fn started_opt_arr_Duration(seed: u64, pattern: u64) -> Option<[std::time::Duration; 2]> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_arr_Duration(s) }

#[blood::visible]
pub fn kept_both_pair_opt_String_u64(seed: u64, pattern: u64, f: Box<dyn FnOnce((Option<String>, u64)) -> (Option<String>, u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_opt_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_opt_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_opt_arr_String(seed: u64, pattern: u64) -> Option<[String; 2]> { let s = &mut Src::<()>::new(seed, pattern); mk_opt_arr_String(s) }

#[blood::visible]
pub fn both_pair_res_String_String_u64(seed: u64, pattern: u64, mut f: impl FnMut((Result<String, String>, u64)) -> (Result<String, String>, u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_pair_res_String_String_u64(s)); let mut o = Out::<()>::new(); sh_pair_res_String_String_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_opt_pair_VecU64_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Option<(Vec<u64>, u64)>) -> Option<(Vec<u64>, u64)> + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_opt_pair_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_opt_pair_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn arg_opt_pair_VecU64_u64(seed: u64, pattern: u64, f: impl FnOnce(Option<(Vec<u64>, u64)>) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_pair_VecU64_u64(s)) }

#[blood::visible]
pub fn answer_err_opt_pair_VecU64_u64(f: impl Fn() -> Result<u64, Option<(Vec<u64>, u64)>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_opt_pair_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_pair_pair_VecU64_u64_u64(f: impl Fn() -> ((Vec<u64>, u64), u64)) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_pair_VecU64_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn both_arr_pair_VecU64_u64(seed: u64, pattern: u64, f: impl Fn([(Vec<u64>, u64); 2]) -> [(Vec<u64>, u64); 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_arr_pair_VecU64_u64(s)); let mut o = Out::<()>::new(); sh_arr_pair_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn result_arr_pair_VecU64_u64(seed: u64, pattern: u64) -> [(Vec<u64>, u64); 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_pair_VecU64_u64(s) }

#[blood::visible]
pub async fn param_awaited_arr_pair_VecU64_u64(x: [(Vec<u64>, u64); 2], to: u64) -> String { assert_eq!(to, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_pair_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_arr_pair_VecU64_u64(x: [(Vec<u64>, u64); 2], token: u64) -> String { assert_eq!(token, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_pair_VecU64_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn started_pair_arr_VecU64_u64(seed: u64, pattern: u64) -> ([Vec<u64>; 2], u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_VecU64_u64(s) }

#[blood::visible]
pub fn arg_pair_pair_VecString_u64_u64(seed: u64, pattern: u64, f: impl Fn(((Vec<String>, u64), u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_pair_VecString_u64_u64(s)) }

#[blood::visible]
pub fn kept_answer_pair_pair_VecString_u64_u64(f: Box<dyn Fn() -> ((Vec<String>, u64), u64) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_pair_VecString_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn fallible_arr_pair_VecString_u64(seed: u64, pattern: u64) -> Result<[(Vec<String>, u64); 2], String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_arr_pair_VecString_u64(s)) }

#[blood::visible]
pub fn answer_arr_pair_VecString_u64(f: impl Fn() -> [(Vec<String>, u64); 2]) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_pair_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_arr_pair_VecString_u64(mut f: impl FnMut() -> Result<[(Vec<String>, u64); 2], String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_arr_pair_VecString_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_arr_pair_VecString_u64(seed: u64, pattern: u64, f: Box<dyn Fn([(Vec<String>, u64); 2]) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_pair_VecString_u64(s)) }

#[blood::visible]
pub async fn param_awaited_res_pair_VecString_u64_String(x: Result<(Vec<String>, u64), String>, one: u64) -> String { assert_eq!(one, 4242); turn().await; let mut o = Out::<()>::new(); sh_res_pair_VecString_u64_String(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_opt_arr_VecString(x: Option<[Vec<String>; 2]>, one: u64) -> String { assert_eq!(one, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_arr_VecString(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_arr_VecString_u64(seed: u64, pattern: u64) -> ([Vec<String>; 2], u64) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_VecString_u64(s) }

#[blood::visible]
pub fn answer_err_pair_pair_Plain_u64_u64(f: impl Fn() -> Result<u64, ((Plain, u64), u64)>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_pair_pair_Plain_u64_u64(x, &mut o); o.text }

#[blood::visible]
pub fn arg_arr_pair_Plain_u64(seed: u64, pattern: u64, f: impl Fn([(Plain, u64); 2]) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_arr_pair_Plain_u64(s)) }

#[blood::visible]
pub fn arg_changed_arr_pair_Plain_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [(Plain, u64); 2]) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_pair_Plain_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_arr_pair_Plain_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn kept_answer_arr_pair_Plain_u64(f: Box<dyn Fn() -> [(Plain, u64); 2] + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_pair_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_opt_arr_Plain(x: Option<[Plain; 2]>, to: u64) -> String { assert_eq!(to, 4242); turn().await; let mut o = Out::<()>::new(); sh_opt_arr_Plain(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_opt_arr_Plain = std::collections::VecDeque<Option<[Plain; 2]>>;

#[blood::visible]
pub fn fallible_pair_arr_Plain_u64(seed: u64, pattern: u64) -> Result<([Plain; 2], u64), String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_pair_arr_Plain_u64(s)) }

#[blood::visible]
pub fn answer_pair_arr_Plain_u64(f: impl FnOnce() -> ([Plain; 2], u64)) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_arr_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_pair_arr_Plain_u64(f: impl Fn() -> Result<([Plain; 2], u64), String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_pair_arr_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_pair_arr_Plain_u64(x: ([Plain; 2], u64), inner: u64) -> String { assert_eq!(inner, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_arr_Plain_u64(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_arr_arr_Plain(seed: u64, pattern: u64) -> [[Plain; 2]; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_arr_Plain(s) }

#[blood::visible]
pub async fn started_arr_arr_Plain(seed: u64, pattern: u64) -> [[Plain; 2]; 2] { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_arr_arr_Plain(s) }

#[blood::visible]
pub fn answer_err_arr_pair_Owned_u64(f: impl Fn() -> Result<u64, [(Owned, u64); 2]>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_arr_pair_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_opt_arr_Owned(seed: u64, pattern: u64, f: Box<dyn FnOnce(Option<[Owned; 2]>) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_opt_arr_Owned(s)) }

#[blood::visible]
pub fn kept_answer_opt_arr_Owned(f: Box<dyn Fn() -> Option<[Owned; 2]> + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_opt_arr_Owned(x, &mut o); o.text }

#[blood::visible]
pub fn arg_pair_arr_Owned_u64(seed: u64, pattern: u64, f: impl FnOnce(([Owned; 2], u64)) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_arr_Owned_u64(s)) }

#[blood::visible]
pub async fn param_awaited_pair_arr_Owned_u64(x: ([Owned; 2], u64), size: u64) -> String { assert_eq!(size, 4242); turn().await; let mut o = Out::<()>::new(); sh_pair_arr_Owned_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_arr_arr_Owned(f: impl FnOnce() -> [[Owned; 2]; 2]) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_arr_Owned(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_arr_arr_Owned(f: impl Fn() -> Result<[[Owned; 2]; 2], String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_arr_arr_Owned(x, &mut o); o.text }

#[blood::visible]
pub async fn awaited_pair_u64_res_Owned_String(seed: u64, pattern: u64) -> (u64, Result<Owned, String>) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_u64_res_Owned_String(s) }

#[blood::visible]
pub fn param_arr_pair_Enum_u64(x: [(Enum, u64); 2], number: u64) -> String { assert_eq!(number, 4242); let mut o = Out::<()>::new(); sh_arr_pair_Enum_u64(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_opt_arr_Enum(f: impl Fn() -> Result<u64, Option<[Enum; 2]>>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_opt_arr_Enum(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_pair_arr_Enum_u64(seed: u64, pattern: u64, f: Box<dyn Fn(([Enum; 2], u64)) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_pair_arr_Enum_u64(s)) }

#[blood::visible]
pub fn kept_answer_pair_arr_Enum_u64(mut f: Box<dyn FnMut() -> ([Enum; 2], u64) + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_pair_arr_Enum_u64(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_pair_arr_Enum_u64 = std::collections::VecDeque<([Enum; 2], u64)>;

#[blood::visible]
pub async fn param_started_arr_arr_Enum(x: [[Enum; 2]; 2], value_words: u64) -> String { assert_eq!(value_words, 4242); turn().await; let mut o = Out::<()>::new(); sh_arr_arr_Enum(x, &mut o); o.text }

#[blood::visible]
pub fn answer_res_arr_Enum_String(f: impl Fn() -> Result<[Enum; 2], String>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_res_arr_Enum_String(x, &mut o); o.text }

#[blood::visible]
pub fn answer_ok_res_res_Enum_String_String(mut f: impl FnMut() -> Result<Result<Result<Enum, String>, String>, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_res_res_Enum_String_String(x, &mut o); o.text }

#[blood::visible]
pub async fn started_opt_res_Copied_String(seed: u64, pattern: u64) -> Option<Result<Copied, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_Copied_String(s) }

#[blood::visible]
pub fn kept_both_arr_pair_T_u64<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn([(T, u64); 2]) -> [(T, u64); 2] + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_arr_pair_T_u64(s)); let mut o = Out::new(); sh_arr_pair_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_pair_arr_T_u64<T>(x: ([T; 2], u64), i: u64) -> (String, Vec<T>) { assert_eq!(i, 4242); let mut o = Out::new(); sh_pair_arr_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_pair_arr_T_u64<T>(f: impl FnOnce() -> Result<u64, ([T; 2], u64)>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_pair_arr_T_u64(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn fallible_arr_arr_T<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<[[T; 2]; 2], String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_arr_arr_T(s)) }

#[blood::visible]
pub fn arg_arr_arr_T<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl FnOnce([[T; 2]; 2]) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_arr_arr_T(s)) }

#[blood::visible]
pub fn kept_arg_arr_arr_T<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, mut f: Box<dyn FnMut([[T; 2]; 2]) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_arr_arr_T(s)) }

#[blood::visible]
pub async fn param_awaited_arr_arr_T<T>(x: [[T; 2]; 2], held0: u64) -> (String, Vec<T>) { assert_eq!(held0, 4242); turn().await; let mut o = Out::new(); sh_arr_arr_T(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_arr_arr_T<T> = std::collections::VecDeque<[[T; 2]; 2]>;

#[blood::visible]
pub fn kept_both_arr_arr_VecT<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn Fn([[Vec<T>; 2]; 2]) -> [[Vec<T>; 2]; 2] + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_arr_arr_VecT(s)); let mut o = Out::new(); sh_arr_arr_VecT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_arr_arr_VecT<T>(x: [[Vec<T>; 2]; 2], out: u64) -> (String, Vec<T>) { assert_eq!(out, 4242); let mut o = Out::new(); sh_arr_arr_VecT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_arr_arr_VecT<T>(f: impl FnOnce() -> Result<u64, [[Vec<T>; 2]; 2]>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_arr_arr_VecT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_opt_res_str_String<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Option<Result<&'a str, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_str_String(s) }

#[blood::visible]
pub async fn awaited_opt_res_SliceU64_String<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Option<Result<&'a [u64], String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_SliceU64_String(s) }

#[blood::visible]
pub async fn awaited_opt_res_RefT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<Result<&'a T, String>> { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_res_RefT_String(s) }

#[blood::visible]
pub async fn awaited_opt_res_SliceT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a Shelf<T>) -> Option<Result<&'a [T], String>> { turn().await; let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; mk_opt_res_SliceT_String(s) }

#[blood::visible]
pub async fn awaited_opt_res_RefObj_String<'a>(seed: u64, pattern: u64, owner: &'a Obj) -> Option<Result<&'a Obj, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_RefObj_String(s) }

#[blood::visible]
pub async fn awaited_opt_res_MutT_String<'a, T: 'a>(seed: u64, pattern: u64, shelf: &'a mut Shelf<T>) -> Option<Result<&'a mut T, String>> { turn().await; let s = &mut Src::new(seed, pattern); s.changed = shelf.0.iter_mut().map(Some).collect(); mk_opt_res_MutT_String(s) }

#[blood::visible]
pub async fn awaited_opt_res_MutObj_String<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Option<Result<&'a mut Obj, String>> { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_opt_res_MutObj_String(s) }

#[blood::visible]
pub async fn started_pair_Owned_T<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Owned, T) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_Owned_T(s) }

#[blood::visible]
pub async fn awaited_pair_Enum_Obj(seed: u64, pattern: u64) -> (Enum, Obj) { turn().await; let s = &mut Src::<()>::new(seed, pattern); mk_pair_Enum_Obj(s) }

#[blood::visible]
pub async fn param_started_pair_T_VecT<T: Send + 'static>(x: (T, Vec<T>), held0: u64) -> (String, Vec<T>) { assert_eq!(held0, 4242); turn().await; let mut o = Out::new(); sh_pair_T_VecT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn awaited_pair_T_VecT<T>(seed: u64, pattern: u64, values: Vec<T>) -> (T, Vec<T>) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_T_VecT(s) }

#[blood::visible]
pub async fn started_pair_VecT_Shelf<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>) -> (Vec<T>, Shelf<T>) { turn().await; let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); mk_pair_VecT_Shelf(s) }

#[blood::visible]
pub fn arg_pair_VecT_str<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut((Vec<T>, &str)) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_pair_VecT_str(s)) }

#[blood::visible]
pub fn arg_pair_SliceU64_SliceT<T>(seed: u64, pattern: u64, shelf: &Shelf<T>, f: impl FnOnce((&[u64], &[T])) -> String) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_pair_SliceU64_SliceT(s)) }

#[blood::visible]
pub fn kept_arg_pair_RefT_SliceT<T: Send + 'static>(seed: u64, pattern: u64, shelf: &Shelf<T>, f: Box<dyn Fn((&T, &[T])) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.lent = &shelf.0; f(mk_pair_RefT_SliceT(s)) }

#[blood::visible]
pub fn change_String(x: &mut String, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_String(s)); let mut o = Out::<()>::new(); sh_String(old, &mut o); o.text }

#[blood::visible]
pub fn change_VecU64(x: &mut Vec<u64>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_VecU64(s)); let mut o = Out::<()>::new(); sh_VecU64(old, &mut o); o.text }

#[blood::visible]
pub fn error_Plain(seed: u64, pattern: u64) -> Result<u64, Plain> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_Plain(s)) }

#[blood::visible]
pub fn error_Owned(seed: u64, pattern: u64) -> Result<u64, Owned> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_Owned(s)) }

#[blood::visible]
pub fn error_Enum(seed: u64, pattern: u64) -> Result<u64, Enum> { let s = &mut Src::<()>::new(seed, pattern); Err(mk_Enum(s)) }

#[blood::visible]
pub fn param_Copied(x: Copied, given0: u64) -> String { assert_eq!(given0, 4242); let mut o = Out::<()>::new(); sh_Copied(x, &mut o); o.text }

#[blood::visible]
pub fn change_Copied(x: &mut Copied, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_Copied(s)); let mut o = Out::<()>::new(); sh_Copied(old, &mut o); o.text }

#[blood::visible]
pub fn arg_Copied(seed: u64, pattern: u64, f: impl FnOnce(Copied) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_Copied(s)) }

#[blood::visible]
pub fn kept_arg_Copied(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Copied) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_Copied(s)) }

#[blood::visible]
pub async fn param_awaited_Copied(x: Copied, need: u64) -> String { assert_eq!(need, 4242); turn().await; let mut o = Out::<()>::new(); sh_Copied(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_Copied(x: Copied, number: u64) -> String { assert_eq!(number, 4242); turn().await; let mut o = Out::<()>::new(); sh_Copied(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_Copied = std::collections::VecDeque<Copied>;

#[blood::visible]
pub fn both_Obj(seed: u64, pattern: u64, f: impl FnOnce(Obj) -> Obj) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_Obj(s)); let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub fn kept_both_Obj(seed: u64, pattern: u64, f: Box<dyn Fn(Obj) -> Obj + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_Obj(s)); let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub fn param_Obj(x: Obj, place: u64) -> String { assert_eq!(place, 4242); let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub fn change_Obj(x: &mut Obj, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_Obj(s)); let mut o = Out::<()>::new(); sh_Obj(old, &mut o); o.text }

#[blood::visible]
pub fn arg_Obj(seed: u64, pattern: u64, f: impl Fn(Obj) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_Obj(s)) }

#[blood::visible]
pub fn answer_ok_Obj(f: impl FnOnce() -> Result<Obj, String>) -> String { let x = f().unwrap(); let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub fn answer_err_Obj(f: impl Fn() -> Result<u64, Obj>) -> String { let x = f().unwrap_err(); let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_Obj(seed: u64, pattern: u64, mut f: Box<dyn FnMut(Obj) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_Obj(s)) }

#[blood::visible]
pub fn kept_answer_Obj(f: Box<dyn FnOnce() -> Obj + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_Obj(x: Obj, some: u64) -> String { assert_eq!(some, 4242); turn().await; let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::visible]
pub async fn param_started_Obj(x: Obj, state: u64) -> String { assert_eq!(state, 4242); turn().await; let mut o = Out::<()>::new(); sh_Obj(x, &mut o); o.text }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_Obj = std::collections::VecDeque<Obj>;

#[blood::visible]
pub fn changed_both_T<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(&mut T) -> T) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let mut x = mk_T(s); let y = f(&mut x); let mut o = Out::new(); sh_T(x, &mut o); sh_T(y, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_changed_T<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, mut f: Box<dyn FnMut(&mut T) -> T + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let mut x = mk_T(s); let y = f(&mut x); let mut o = Out::new(); sh_T(x, &mut o); sh_T(y, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn arg_changed_T<T>(seed: u64, pattern: u64, values: Vec<T>, mut f: impl FnMut(&mut T) -> String) -> (String, String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let mut x = mk_T(s); let said = f(&mut x); let mut o = Out::new(); sh_T(x, &mut o); (said, o.text, o.values) }

#[blood::visible]
pub fn change_VecT<T>(x: &mut Vec<T>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_VecT(s)); let mut o = Out::new(); sh_VecT(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn fallible_VecT<T>(seed: u64, pattern: u64, values: Vec<T>) -> Result<Vec<T>, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); Ok(mk_VecT(s)) }

#[blood::visible]
pub fn kept_arg_VecT<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn FnOnce(Vec<T>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_VecT(s)) }

#[blood::visible]
pub async fn param_awaited_VecT<T>(x: Vec<T>, parts: u64) -> (String, Vec<T>) { assert_eq!(parts, 4242); turn().await; let mut o = Out::new(); sh_VecT(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_VecT<T> = std::collections::VecDeque<Vec<T>>;

#[blood::visible]
pub fn both_Shelf<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl Fn(Shelf<T>) -> Shelf<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_Shelf(s)); let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_both_Shelf<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, mut f: Box<dyn FnMut(Shelf<T>) -> Shelf<T> + Send>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let x = f(mk_Shelf(s)); let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn param_Shelf<T>(x: Shelf<T>, size: u64) -> (String, Vec<T>) { assert_eq!(size, 4242); let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn change_Shelf<T>(x: &mut Shelf<T>, seed: u64, pattern: u64, values: Vec<T>) -> (String, Vec<T>) { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); let old = std::mem::replace(x, mk_Shelf(s)); let mut o = Out::new(); sh_Shelf(old, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn arg_Shelf<T>(seed: u64, pattern: u64, values: Vec<T>, f: impl Fn(Shelf<T>) -> String) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_Shelf(s)) }

#[blood::visible]
pub fn answer_ok_Shelf<T>(f: impl Fn() -> Result<Shelf<T>, String>) -> (String, Vec<T>) { let x = f().unwrap(); let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn answer_err_Shelf<T>(mut f: impl FnMut() -> Result<u64, Shelf<T>>) -> (String, Vec<T>) { let x = f().unwrap_err(); let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn kept_arg_Shelf<T: Send + 'static>(seed: u64, pattern: u64, values: Vec<T>, f: Box<dyn FnOnce(Shelf<T>) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.values = values.into_iter().map(Some).collect(); f(mk_Shelf(s)) }

#[blood::visible]
pub fn kept_answer_Shelf<T: Send + 'static>(f: Box<dyn Fn() -> Shelf<T> + Send>) -> (String, Vec<T>) { let x = f(); let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_Shelf<T>(x: Shelf<T>, value_words: u64) -> (String, Vec<T>) { assert_eq!(value_words, 4242); turn().await; let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_started_Shelf<T: Send + 'static>(x: Shelf<T>, word0_0: u64) -> (String, Vec<T>) { assert_eq!(word0_0, 4242); turn().await; let mut o = Out::new(); sh_Shelf(x, &mut o); (o.text, o.values) }

#[blood::expose(methods = [new, push_back, pop_back])]
pub type element_Shelf<T> = std::collections::VecDeque<Shelf<T>>;

#[blood::visible]
pub fn param_str(x: &str, a0: u64) -> String { assert_eq!(a0, 4242); let mut o = Out::<()>::new(); sh_str(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_str(x: &str, call: u64) -> String { assert_eq!(call, 4242); turn().await; let mut o = Out::<()>::new(); sh_str(x, &mut o); o.text }

#[blood::visible]
pub fn param_SliceU64(x: &[u64], given0: u64) -> String { assert_eq!(given0, 4242); let mut o = Out::<()>::new(); sh_SliceU64(x, &mut o); o.text }

#[blood::visible]
pub async fn param_awaited_SliceU64(x: &[u64], inner: u64) -> String { assert_eq!(inner, 4242); turn().await; let mut o = Out::<()>::new(); sh_SliceU64(x, &mut o); o.text }

#[blood::visible]
pub fn param_RefT<T: Clone>(x: &T, len: u64) -> (String, Vec<T>) { assert_eq!(len, 4242); let mut o = Out::new(); sh_RefT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_RefT<T: Clone>(x: &T, number: u64) -> (String, Vec<T>) { assert_eq!(number, 4242); turn().await; let mut o = Out::new(); sh_RefT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub async fn param_awaited_SliceT<T: Clone>(x: &[T], reply: u64) -> (String, Vec<T>) { assert_eq!(reply, 4242); turn().await; let mut o = Out::new(); sh_SliceT(x, &mut o); (o.text, o.values) }

#[blood::visible]
pub fn arg_RefObj(seed: u64, pattern: u64, f: impl FnOnce(&Obj) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_RefObj(s)) }

#[blood::visible]
pub fn kept_arg_RefObj(seed: u64, pattern: u64, f: Box<dyn Fn(&Obj) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_RefObj(s)) }

#[blood::visible]
pub async fn param_awaited_RefObj(x: &Obj, slot: u64) -> String { assert_eq!(slot, 4242); turn().await; let mut o = Out::<()>::new(); sh_RefObj(x, &mut o); o.text }

#[blood::visible]
pub fn kept_arg_MutT<T: Send + 'static>(seed: u64, pattern: u64, shelf: &mut Shelf<T>, mut f: Box<dyn FnMut(&mut T) -> String + Send>) -> String { let s = &mut Src::new(seed, pattern); s.changed = shelf.0.iter_mut().map(Some).collect(); f(mk_MutT(s)) }

#[blood::visible]
pub fn fallible_MutObj<'a>(seed: u64, pattern: u64, owner: &'a mut Obj) -> Result<&'a mut Obj, String> { if seed == 0 { return Err("no value".into()) } let s = &mut Src::<()>::new(seed, pattern); Ok(mk_MutObj(s)) }

#[blood::visible]
pub fn arg_MutObj(seed: u64, pattern: u64, f: impl Fn(&mut Obj) -> String) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_MutObj(s)) }

#[blood::visible]
pub fn kept_arg_MutObj(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut Obj) -> String + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); f(mk_MutObj(s)) }

#[blood::visible]
pub fn change_vec_u64(x: &mut Vec<u64>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_vec_u64(s)); let mut o = Out::<()>::new(); sh_vec_u64(old, &mut o); o.text }

#[blood::visible]
pub fn change_vec_bool(x: &mut Vec<bool>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_vec_bool(s)); let mut o = Out::<()>::new(); sh_vec_bool(old, &mut o); o.text }

#[blood::visible]
pub fn change_vec_f64(x: &mut Vec<f64>, seed: u64, pattern: u64) -> String { let s = &mut Src::<()>::new(seed, pattern); let old = std::mem::replace(x, mk_vec_f64(s)); let mut o = Out::<()>::new(); sh_vec_f64(old, &mut o); o.text }

#[blood::visible]
pub fn both_vec_String(seed: u64, pattern: u64, f: impl Fn(Vec<String>) -> Vec<String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_vec_String(s)); let mut o = Out::<()>::new(); sh_vec_String(x, &mut o); o.text }

#[blood::visible]
pub fn both_box_String(seed: u64, pattern: u64, f: impl FnOnce(Box<String>) -> Box<String>) -> String { let s = &mut Src::<()>::new(seed, pattern); let x = f(mk_box_String(s)); let mut o = Out::<()>::new(); sh_box_String(x, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_arr_pair_u64_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [(u64, u64); 2]) -> [(u64, u64); 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_pair_u64_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_pair_u64_u64(x, &mut o); sh_arr_pair_u64_u64(y, &mut o); o.text }

#[blood::visible]
pub fn arg_changed_opt_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut Option<[u64; 2]>) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_opt_arr_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_opt_arr_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn changed_both_pair_arr_u64_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut ([u64; 2], u64)) -> ([u64; 2], u64)) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_arr_u64_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_arr_u64_u64(x, &mut o); sh_pair_arr_u64_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_pair_arr_u64_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut ([u64; 2], u64)) -> ([u64; 2], u64) + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_arr_u64_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_pair_arr_u64_u64(x, &mut o); sh_pair_arr_u64_u64(y, &mut o); o.text }

#[blood::visible]
pub fn result_pair_arr_u64_u64(seed: u64, pattern: u64) -> ([u64; 2], u64) { let s = &mut Src::<()>::new(seed, pattern); mk_pair_arr_u64_u64(s) }

#[blood::visible]
pub fn arg_changed_pair_arr_u64_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut ([u64; 2], u64)) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_pair_arr_u64_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_pair_arr_u64_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn changed_both_arr_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [[u64; 2]; 2]) -> [[u64; 2]; 2]) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_arr_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); sh_arr_arr_u64(y, &mut o); o.text }

#[blood::visible]
pub fn kept_changed_arr_arr_u64(seed: u64, pattern: u64, mut f: Box<dyn FnMut(&mut [[u64; 2]; 2]) -> [[u64; 2]; 2] + Send>) -> String { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_arr_u64(s); let y = f(&mut x); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); sh_arr_arr_u64(y, &mut o); o.text }

#[blood::visible]
pub fn result_arr_arr_u64(seed: u64, pattern: u64) -> [[u64; 2]; 2] { let s = &mut Src::<()>::new(seed, pattern); mk_arr_arr_u64(s) }

#[blood::visible]
pub fn arg_changed_arr_arr_u64(seed: u64, pattern: u64, mut f: impl FnMut(&mut [[u64; 2]; 2]) -> String) -> (String, String) { let s = &mut Src::<()>::new(seed, pattern); let mut x = mk_arr_arr_u64(s); let said = f(&mut x); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); (said, o.text) }

#[blood::visible]
pub fn kept_answer_arr_arr_u64(f: Box<dyn FnOnce() -> [[u64; 2]; 2] + Send>) -> String { let x = f(); let mut o = Out::<()>::new(); sh_arr_arr_u64(x, &mut o); o.text }
