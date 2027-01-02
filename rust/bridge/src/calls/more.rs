//! Closures of which the crate asks for more: several of one type, copies that Rust keeps, ones that Rust has for ever, and
//! function pointers.

use crate::calls::Item;
use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;
use std::thread;

/// Both have one type, so Rust may put one in the place of the other.
#[cfg_attr(blood, blood::visible)]
pub fn exchanged<F: FnMut(&str) -> String>(mut first: F, mut second: F) -> String {
    std::mem::swap(&mut first, &mut second);
    first("a") + &second("b") + &first("c")
}

#[cfg_attr(blood, blood::visible)]
pub fn exchanged_on_a_thread<F: Fn(Item) -> Item + Send + 'static>(item: Item, first: F, second: F) -> Item {
    thread::spawn(move || second(first(item))).join().unwrap()
}

#[cfg_attr(blood, blood::visible)]
pub fn folded_by<T, F: FnMut(T) -> T>(value: T, one: F, other: F) -> T {
    [one, other].into_iter().fold(value, |value, mut f| f(value))
}

/// The closure is `Copy` and outlives the call, so nothing says when its state ends.
#[cfg_attr(blood, blood::visible)]
pub fn copied_to_threads(n: u64, f: impl Fn(u64) -> u64 + Copy + Send + 'static) -> u64 {
    let all: Vec<_> = (0..n).map(|i| thread::spawn(move || f(i))).collect();
    all.into_iter().map(|thread| thread.join().unwrap()).sum()
}

/// Each thread has its own copy, and they change one state, in turns.
#[cfg_attr(blood, blood::visible)]
pub fn cloned_to_threads(n: u64, f: impl FnMut(u64) -> u64 + Clone + Send + 'static) -> u64 {
    let run = |mut f: Box<dyn FnMut(u64) -> u64 + Send>| thread::spawn(move || (0..100).map(|i| f(i)).max().unwrap());
    let all: Vec<_> = (0..n).map(|_| run(Box::new(f.clone()))).collect();
    all.into_iter().map(|thread| thread.join().unwrap()).max().unwrap()
}

/// A copy that is called while another one runs, on one thread.
#[cfg_attr(blood, blood::visible)]
pub struct Echo<'a>(std::cell::RefCell<Box<dyn FnMut(u64) + 'a>>);

impl Echo<'_> {
    pub fn call(&self, n: u64) {
        (self.0.borrow_mut())(n);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn echoed(f: impl FnMut(&Echo<'_>, u64) + Clone + 'static) {
    let mut again = f.clone();
    let nothing = || Echo(std::cell::RefCell::new(Box::new(|_| {})));
    let echo = Echo(std::cell::RefCell::new(Box::new(move |n| again(&nothing(), n))));
    let mut f = f;
    f(&echo, 0);
}

/// Every copy of a closure that is called once.
#[cfg_attr(blood, blood::visible)]
pub fn once_each(names: &[&str], f: impl FnOnce(&str) -> Item + Clone + Send + 'static) -> u64 {
    names.iter().map(|name| f.clone()(name).id()).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn for_ever(f: &'static (dyn Fn(u64) -> u64 + Sync)) -> u64 {
    thread::spawn(|| f(1)).join().unwrap() + f(2)
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_for_ever<F: FnMut(u64) -> u64>(f: &'static mut F) -> u64 {
    f(1);
    f(2)
}

// ---- function pointers

#[cfg_attr(blood, blood::visible)]
pub fn pointed(n: u64, f: fn(u64) -> u64) -> u64 {
    (0..n).map(f).sum()
}

/// For C, and with values that take more than a word.
#[cfg_attr(blood, blood::visible)]
pub fn pointed_from_c(f: extern "C" fn(u64, f64) -> f64) -> f64 {
    f(1, 0.5) + f(2, 0.25)
}

#[cfg_attr(blood, blood::visible)]
pub fn named_by(names: &[&str], f: fn(&str, Item) -> Option<String>) -> Vec<String> {
    names.iter().enumerate().filter_map(|(i, name)| f(name, Item::new(i as u64, name))).collect()
}

/// Remembers functions: a table of them, as plugins have.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Plugins {
    all: Vec<fn(&str) -> Result<u64, String>>,
}

impl Plugins {
    pub fn new() -> Plugins {
        Plugins::default()
    }
    /// Whether it was not there before.
    pub fn add(&mut self, f: fn(&str) -> Result<u64, String>) -> bool {
        let is_new = !self.all.iter().any(|known| std::ptr::fn_addr_eq(*known, f));
        self.all.push(f);
        is_new
    }
    pub fn call(&self, i: usize, text: &str) -> Result<u64, String> {
        self.all[i](text)
    }
}

/// No closure of Rust's has these, and a pointer has them.
#[cfg_attr(blood, blood::visible)]
pub fn different<F: Fn(&str) -> u64 + Debug + Eq + Hash>(first: F, second: F) -> u64 {
    assert!(format!("{first:?}").starts_with("0x"));
    first("a") + second("bc") + HashSet::from([first, second]).len() as u64 * 10
}

#[cfg_attr(blood, blood::visible)]
pub async fn pointed_later(f: fn(u64) -> u64) -> u64 {
    f(20) + 1
}

// ---- closures that need not be there

#[cfg_attr(blood, blood::visible)]
pub fn summed_by(list: &[u64], f: Option<impl Fn(u64) -> u64>) -> u64 {
    list.iter().map(|n| f.as_ref().map_or(*n, |f| f(*n))).sum()
}

type Progress<'a> = Option<&'a mut dyn FnMut(&str)>;

/// The second is asked first, and the first hears of it.
#[cfg_attr(blood, blood::visible)]
pub async fn fetched(url: &str, mut progress: Progress<'_>, check: Option<&dyn Fn(&str) -> Result<(), String>>) -> Result<String, String> {
    if let Some(check) = check {
        check(url)?;
    }
    if let Some(progress) = &mut progress {
        progress(url);
    }
    Ok(url.to_uppercase())
}

/// One that is kept, with what it gives taken by Rust.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Maker {
    make: Option<Box<dyn FnMut(u64) -> Item + Send>>,
}

impl Maker {
    pub fn new() -> Maker {
        Maker::default()
    }
    /// Drops the one before.
    pub fn set(&mut self, make: Option<Box<dyn FnMut(u64) -> Item + Send>>) {
        self.make = make;
    }
    pub fn make(&mut self, n: u64) -> Option<Item> {
        self.make.as_mut().map(|make| make(n))
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn maybe_pointed(f: Option<fn(u64) -> u64>) -> u64 {
    f.map_or(0, |f| f(1))
}
