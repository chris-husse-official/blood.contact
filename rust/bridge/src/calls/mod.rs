//! Functions that call a closure of Blood's while they run: every way to take one, and everything that crosses.

pub mod called;
pub mod described;
pub mod given;
pub mod by_trait;
pub mod handed;
pub mod in_type;
pub mod lends;
pub mod more;
pub mod systems;
pub mod values;
pub mod waits;

use std::cell::RefCell;
use std::cmp::Ordering;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

// ---- ways to take a closure

#[cfg_attr(blood, blood::visible)]
pub fn sum_of(n: u64, f: impl Fn(u64) -> u64) -> u64 {
    (0..n).map(f).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn count_where<F>(n: u64, wanted: F) -> u64
where
    F: Fn(u64) -> bool,
{
    (0..n).filter(|i| wanted(*i)).count() as u64
}

#[cfg_attr(blood, blood::visible)]
pub fn visit(list: &[i32], f: &mut dyn FnMut(i32)) {
    list.iter().for_each(|x| f(*x));
}

#[cfg_attr(blood, blood::visible)]
pub fn weigh(n: u8, f: &dyn Fn(u8, f32) -> f64) -> f64 {
    (0..n).map(|i| f(i, f32::from(i) / 2.0)).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn visit_with<F: FnMut(i16) + ?Sized>(from: i16, to: i16, f: &mut F) {
    (from..to).for_each(f);
}

/// Calls it once, or not at all.
#[cfg_attr(blood, blood::visible)]
pub fn or_else(value: Option<u64>, make: impl FnOnce() -> u64) -> u64 {
    value.unwrap_or_else(make)
}

#[cfg_attr(blood, blood::visible)]
pub fn both(n: u64, mut first: impl FnMut(u64) -> u64, mut second: impl FnMut(u64) -> u64) -> u64 {
    (0..n).fold(0, |sum, i| sum + first(i) * second(i))
}

// ---- numbers and plain data

#[cfg_attr(blood, blood::visible)]
pub fn sort_by_key(list: &mut [u64], key: impl FnMut(&u64) -> u64) {
    list.sort_by_key(key);
}

#[cfg_attr(blood, blood::visible)]
pub fn sort_by(list: &mut [f64], compare: impl FnMut(&f64, &f64) -> Ordering) {
    list.sort_by(compare);
}

#[cfg_attr(blood, blood::visible)]
// site: retain
pub fn retain(list: &[u64], keep: impl FnMut(&u64) -> bool) -> Vec<u64> { // site-part: closure "FnMut(&u64) -> bool"
    let mut list = list.to_vec();
    list.retain(keep);
    list
}
// site: end

#[cfg_attr(blood, blood::visible)]
pub fn filter_map(n: u64, f: impl FnMut(u64) -> Option<i32>) -> Vec<i32> {
    (0..n).filter_map(f).collect()
}

/// The closure changes each number where it is.
#[cfg_attr(blood, blood::visible)]
pub fn adjust(list: &mut [i64], f: impl FnMut(&mut i64)) {
    list.iter_mut().for_each(f);
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq)]
#[repr(C)]
pub struct CallPoint {
    pub x: f64,
    pub y: f64,
}

/// More words than a call has registers for.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct CallWide {
    pub at: CallPoint,
    pub to: CallPoint,
    pub id: Option<u32>,
    pub is_open: bool,
}

#[cfg_attr(blood, blood::visible)]
pub enum Step {
    Go,
    Skip(u32),
    Stop,
}

/// Goes over the numbers below `n` as the closure says, and gives those that it has seen.
#[cfg_attr(blood, blood::visible)]
pub fn walk(n: u32, mut f: impl FnMut(u32) -> Step) -> Vec<u32> {
    let (mut i, mut seen) = (0, Vec::new());
    while i < n {
        seen.push(i);
        i += match f(i) {
            Step::Go => 1,
            Step::Skip(k) => 1 + k,
            Step::Stop => break,
        };
    }
    seen
}

#[cfg_attr(blood, blood::visible)]
pub fn move_all(points: &mut [CallPoint], f: impl FnMut(&mut CallPoint)) {
    points.iter_mut().for_each(f);
}

#[cfg_attr(blood, blood::visible)]
pub fn grow(wide: CallWide, n: u64, f: impl Fn(CallWide, u64) -> CallWide) -> CallWide {
    (0..n).fold(wide, f)
}

#[cfg_attr(blood, blood::visible)]
pub fn centre(points: &[CallPoint], f: impl Fn(&[CallPoint]) -> CallPoint) -> CallPoint {
    f(points)
}

// ---- texts and lists

#[cfg_attr(blood, blood::visible)]
pub fn each_word(text: &str, f: impl FnMut(&str)) {
    text.split_whitespace().for_each(f);
}

#[cfg_attr(blood, blood::visible)]
pub fn map_words(text: &str, f: impl FnMut(&str) -> String) -> String {
    text.split_whitespace().map(f).collect::<Vec<_>>().join(" ")
}

/// The closure gets a text of its own.
#[cfg_attr(blood, blood::visible)]
pub fn give_words(text: &str, f: impl FnMut(String) -> Option<String>) -> u64 {
    text.split_whitespace().map(String::from).filter_map(f).map(|word| word.len() as u64).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn map_chunks(list: &[u32], size: usize, f: impl FnMut(&[u32]) -> Vec<u32>) -> Vec<u32> {
    list.chunks(size).flat_map(f).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn map_rows(rows: &[Vec<String>], f: impl FnMut(Vec<String>) -> Vec<String>) -> Vec<Vec<String>> {
    rows.iter().cloned().map(f).collect()
}

/// The closure may get nothing.
#[cfg_attr(blood, blood::visible)]
pub fn pairs(text: &str, mut f: impl FnMut(&str, Option<&str>)) {
    let mut words = text.split_whitespace();
    while let Some(first) = words.next() {
        f(first, words.next());
    }
}

// ---- objects

static LIVE: AtomicI64 = AtomicI64::new(0);

/// How many `Item`s there are.
#[cfg_attr(blood, blood::visible)]
pub fn live() -> i64 {
    LIVE.load(Relaxed)
}

#[cfg_attr(blood, blood::visible)]
pub struct Item {
    id: u64,
    name: String,
}

impl Drop for Item {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Relaxed);
    }
}

impl Item {
    pub fn new(id: u64, name: &str) -> Item {
        LIVE.fetch_add(1, Relaxed);
        Item { id, name: name.into() }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn rename(&mut self, name: &str) {
        self.name = name.into();
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Bag {
    items: Vec<Item>,
}

/// `Iterator::fold` with two numbers
#[cfg_attr(blood, blood::visible)]
pub fn fold(list: &[u64], start: (u64, i32), f: impl FnMut((u64, i32), &u64) -> (u64, i32)) -> (u64, i32) {
    list.iter().fold(start, f)
}

#[cfg_attr(blood, blood::visible)]
pub fn map_chars(text: &str, f: impl FnMut(char) -> char) -> String {
    text.chars().map(f).collect()
}

/// `String::retain`
#[cfg_attr(blood, blood::visible)]
pub fn keep_chars(text: &str, f: impl FnMut(char) -> bool) -> String {
    let mut text = text.to_owned();
    text.retain(f);
    text
}

/// What `enumerate` and `zip` give a closure: borrows in tuples.
#[cfg_attr(blood, blood::visible)]
pub fn label(text: &str, bag: &Bag, f: impl FnMut((&str, &Item)) -> (String, u64)) -> Vec<String> {
    text.split(' ').zip(&bag.items).map(f).map(|(name, n)| format!("{name}{n}")).collect()
}

/// Gives a text of which each word is either borrowed or made.
#[cfg_attr(blood, blood::visible)]
pub fn each_cow(text: &str, f: impl FnMut(std::borrow::Cow<'_, str>)) {
    text.split(' ')
        .map(|word| if word.len() > 2 { word.to_uppercase().into() } else { std::borrow::Cow::Borrowed(word) })
        .for_each(f);
}

/// A closure next to a value of any type of Blood. Rust drops the value if it doesn't give it back.
#[cfg_attr(blood, blood::visible)]
pub fn keep_if<T, F: FnMut(u8) -> bool>(value: T, mut keep: F, tries: u8) -> Option<T> {
    (0..tries).all(|i| keep(i)).then_some(value)
}

/// An object of one byte, so a list has them at every address.
#[cfg_attr(blood, blood::visible)]
pub struct Tiny {
    n: u8,
}

impl Tiny {
    pub fn n(&self) -> u8 {
        self.n
    }
    pub fn double(&mut self) {
        self.n *= 2;
    }
}

/// Lends each to be changed, and then all to be read.
#[cfg_attr(blood, blood::visible)]
pub fn each_tiny(count: u8, change: impl FnMut(&mut Tiny), read: impl FnMut(&Tiny)) {
    let mut all: Vec<_> = (0..count).map(|n| Tiny { n }).collect();
    all.iter_mut().for_each(change);
    all.iter().for_each(read);
}

/// A part of a text, which it borrows.
#[cfg_attr(blood, blood::visible)]
pub struct Part<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Part<'t> {
    pub fn text(&self) -> &'t str {
        self.text
    }

    pub fn at(&self) -> usize {
        self.at
    }
}

impl Bag {
    pub(crate) fn slice(&self) -> &[Item] {
        &self.items
    }

    pub(crate) fn slice_mut(&mut self) -> &mut [Item] {
        &mut self.items
    }

    pub(crate) fn into_vec(self) -> Vec<Item> {
        self.items
    }

    pub fn new() -> Bag {
        Bag { items: Vec::new() }
    }

    pub fn fill(n: u64, f: impl FnMut(u64) -> Item) -> Bag {
        Bag { items: (0..n).map(f).collect() }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn each(&self, f: impl FnMut(&Item)) {
        self.items.iter().for_each(f);
    }

    pub fn each_mut(&mut self, f: impl FnMut(&mut Item)) {
        self.items.iter_mut().for_each(f);
    }

    pub fn retain(&mut self, keep: impl FnMut(&Item) -> bool) {
        self.items.retain(keep);
    }

    /// Gives every item away.
    pub fn drain(&mut self, f: impl FnMut(Item)) {
        self.items.drain(..).for_each(f);
    }

    /// Gives every item away, and keeps what comes back.
    pub fn replace(&mut self, f: impl FnMut(Item) -> Option<Item>) {
        self.items = std::mem::take(&mut self.items).into_iter().filter_map(f).collect();
    }

    pub fn find_or(&self, id: u64, f: impl FnOnce(Option<&Item>) -> String) -> String {
        f(self.items.iter().find(|item| item.id == id))
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn each_part(text: &str, mut f: impl FnMut(&Part<'_>)) {
    text.split(',').enumerate().for_each(|(at, text)| f(&Part { text, at }));
}

#[cfg_attr(blood, blood::visible)]
pub fn give_parts(text: &str, mut f: impl FnMut(Part<'_>)) {
    text.split(',').enumerate().for_each(|(at, text)| f(Part { text, at }));
}

// ---- closures that can fail

#[cfg_attr(blood, blood::visible)]
#[derive(Debug, PartialEq)]
pub struct Refused {
    pub at: u64,
}

/// Every answer fits into two registers.
#[cfg_attr(blood, blood::visible)]
pub fn try_sum(n: u64, mut f: impl FnMut(u64) -> Result<u64, Refused>) -> Result<u64, Refused> {
    (0..n).try_fold(0, |sum, i| Ok(sum + f(i)?))
}

/// One of the answers does not.
#[cfg_attr(blood, blood::visible)]
pub fn try_each(text: &str, mut f: impl FnMut(&str) -> Result<(), String>) -> Result<u64, String> {
    text.split_whitespace().try_fold(0, |n, word| f(word).map(|()| n + 1))
}

#[cfg_attr(blood, blood::visible)]
pub fn try_items(n: u64, f: impl FnMut(u64) -> Result<Item, String>) -> Result<Bag, String> {
    Ok(Bag { items: (0..n).map(f).collect::<Result<_, _>>()? })
}

// ---- closures that are called while they run

/// Reaches a closure that runs already.
#[cfg_attr(blood, blood::visible)]
pub struct Again<'a>(&'a dyn Fn(u64));

impl Again<'_> {
    pub fn call(&self, n: u64) {
        (self.0)(n)
    }
}

/// Calls `f` with 0 and a way to call `other`, which is a copy of it.
fn nested(f: impl FnOnce(&Again<'_>, u64), other: impl Fn(&Again<'_>, u64)) {
    let nothing = Again(&|_| ());
    f(&Again(&|n| other(&nothing, n)), 0)
}

#[cfg_attr(blood, blood::visible)]
pub fn shared(f: impl Fn(&Again<'_>, u64)) {
    nested(&f, &f)
}

#[cfg_attr(blood, blood::visible)]
pub fn shared_copy<F: Fn(&Again<'_>, u64) + Copy>(f: F) {
    nested(f, f)
}

#[cfg_attr(blood, blood::visible)]
pub fn cloned_mut(f: impl FnMut(&Again<'_>, u64) + Clone) {
    let other = RefCell::new(f.clone());
    nested(f, |again, n| (other.borrow_mut())(again, n))
}

#[cfg_attr(blood, blood::visible)]
pub fn copied_mut<F: FnMut(&Again<'_>, u64) + Copy>(f: &F) {
    let other = RefCell::new(*f);
    nested(*f, |again, n| (other.borrow_mut())(again, n))
}

#[cfg_attr(blood, blood::visible)]
pub fn cloned_once(f: impl FnOnce(&Again<'_>, u64) + Clone) {
    nested(f.clone(), |again, n| f.clone()(again, n))
}

/// One after the other, which is what most crates want a copy for.
#[cfg_attr(blood, blood::visible)]
pub fn in_turn(mut f: impl FnMut(u64) + Clone) {
    f.clone()(1);
    f(2);
}

// ---- panics

/// Panics after the closure has run.
#[cfg_attr(blood, blood::visible)]
pub fn call_and_panic(f: impl FnOnce(u64)) {
    f(1);
    panic!("after the closure");
}

#[cfg_attr(blood, blood::visible)]
pub fn panic_now() {
    panic!("inside a closure");
}
