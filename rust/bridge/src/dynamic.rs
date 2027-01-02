//! Trait objects: what takes a `&dyn Trait` or a `Box<dyn Trait>`, the ways into one from each type with the trait, and traits
//! of Rust's that are implemented in Blood.

use crate::calls::{Item, Refused};
use std::fmt::Debug;
use std::io::{Read, Write};
use std::sync::Arc;

pub trait DynShape {
    fn area(&self) -> f64;
    fn grow(&mut self, by: f64);
}

/// An object, which counts while it is there.
#[cfg_attr(blood, blood::visible)]
pub struct DynSquare {
    side: f64,
    of: Item,
}

impl DynSquare {
    pub fn new(side: f64) -> DynSquare {
        DynSquare { side, of: Item::new(0, "square") }
    }
    pub fn side(&self) -> f64 {
        self.side
    }
}

impl DynShape for DynSquare {
    fn area(&self) -> f64 {
        assert_eq!(self.of.id(), 0);
        self.side * self.side
    }
    fn grow(&mut self, by: f64) {
        self.side *= by;
    }
}

/// Blood has it as its bytes, and as plain data: neither has a place in Rust.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct DynBits {
    bits: u64,
}

impl DynBits {
    pub fn new(bits: u64) -> DynBits {
        DynBits { bits }
    }
}

impl DynShape for DynBits {
    fn area(&self) -> f64 {
        self.bits as f64
    }
    fn grow(&mut self, by: f64) {
        self.bits *= by as u64;
    }
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct DynDot {
    pub at: f64,
}

impl DynShape for DynDot {
    fn area(&self) -> f64 {
        self.at
    }
    fn grow(&mut self, by: f64) {
        self.at += by;
    }
}

/// One that borrows.
#[cfg_attr(blood, blood::visible)]
pub struct DynCut<'a> {
    parts: &'a [f64],
}

impl<'a> DynCut<'a> {
    pub fn new(parts: &'a [f64]) -> DynCut<'a> {
        DynCut { parts }
    }
}

impl DynShape for DynCut<'_> {
    fn area(&self) -> f64 {
        self.parts.iter().sum()
    }
    fn grow(&mut self, _: f64) {
        self.parts = &self.parts[1..];
    }
}

// ---- lent

#[cfg_attr(blood, blood::visible)]
pub fn dyn_area(of: &dyn DynShape) -> f64 {
    of.area()
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_grow(of: &mut dyn DynShape, by: f64) {
    of.grow(by)
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_maybe(of: Option<&dyn DynShape>) -> f64 {
    of.map_or(-1.0, |of| of.area())
}

/// Whatever it is holds nothing that is borrowed.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_static(of: &(dyn DynShape + 'static)) -> f64 {
    of.area()
}

#[cfg_attr(blood, blood::visible)]
pub async fn dyn_later(of: &(dyn DynShape + Sync)) -> f64 {
    std::future::ready(()).await;
    of.area()
}

#[cfg_attr(blood, blood::visible)]
pub async fn dyn_soon<'a>(of: &'a (dyn DynShape + Sync)) -> &'a (dyn DynShape + Sync) {
    std::future::ready(of).await
}

/// Keeps one for as long as it is lent.
#[cfg_attr(blood, blood::visible)]
pub struct DynViewer<'a> {
    all: Vec<&'a dyn DynShape>,
}

impl<'a> DynViewer<'a> {
    pub fn new(first: &'a dyn DynShape) -> DynViewer<'a> {
        DynViewer { all: vec![first] }
    }
    pub fn total(&self) -> f64 {
        self.all.iter().map(|of| of.area()).sum()
    }
}

// ---- lent by Rust

/// Has some of its own, and lends them.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct DynRoom {
    all: Vec<Box<dyn DynShape>>,
}

impl DynRoom {
    pub fn new() -> DynRoom {
        DynRoom::default()
    }
    pub fn add(&mut self, one: Box<dyn DynShape>) {
        self.all.push(one);
    }
    pub fn first(&self) -> &dyn DynShape {
        &*self.all[0]
    }
    pub fn first_mut(&mut self) -> &mut dyn DynShape {
        &mut *self.all[0]
    }
    pub fn at(&self, at: usize) -> Option<&(dyn DynShape + 'static)> {
        self.all.get(at).map(|one| &**one)
    }
    pub fn ends(&self) -> Result<(&dyn DynShape, &dyn DynShape), Refused> {
        match &self.all[..] {
            [] => Err(Refused { at: 0 }),
            [first, .., last] => Ok((&**first, &**last)),
            [one] => Ok((&**one, &**one)),
        }
    }
    pub fn each(&self, mut f: impl FnMut(&dyn DynShape)) {
        self.all.iter().for_each(|one| f(&**one));
    }
    pub fn each_mut(&mut self, f: &mut dyn FnMut(&mut dyn DynShape, usize)) {
        self.all.iter_mut().enumerate().for_each(|(i, one)| f(&mut **one, i));
    }
    pub fn maybe(&self, at: usize, f: impl Fn(Option<&dyn DynShape>) -> f64) -> f64 {
        f(self.all.get(at).map(|one| &**one as &dyn DynShape))
    }
}

/// Gives the one that it got.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_wider<'a>(a: &'a dyn DynShape, b: &'a dyn DynShape) -> &'a dyn DynShape {
    if a.area() > b.area() { a } else { b }
}

/// A trait whose methods get one.
pub trait DynVisitor {
    fn visit(&mut self, of: &dyn DynShape, n: u32) -> f64;
    fn change(&self, of: &mut dyn DynShape);
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_visited(room: &mut DynRoom, mut by: Box<dyn DynVisitor>) -> f64 {
    room.all.iter_mut().zip(0..).map(|(one, n)| {
        by.change(&mut **one);
        by.visit(&**one, n)
    }).sum()
}

// ---- in a list

#[cfg_attr(blood, blood::visible)]
pub fn dyn_among(all: &[&dyn DynShape]) -> f64 {
    all.iter().map(|one| one.area()).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_last<'a>(all: Vec<&'a dyn DynShape>) -> Option<&'a dyn DynShape> {
    all.last().copied()
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_grow_all(all: &mut [&mut dyn DynShape], by: f64) {
    all.iter_mut().for_each(|one| one.grow(by));
}

/// The one with the largest area, out of the list.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_largest<'a>(all: Vec<&'a mut (dyn DynShape + 'a)>) -> Option<&'a mut (dyn DynShape + 'a)> {
    all.into_iter().max_by(|a, b| a.area().total_cmp(&b.area()))
}

/// Puts another one into the place of the first.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_replace_first<'a>(all: &mut [&'a mut (dyn DynShape + 'a)], by: &'a mut (dyn DynShape + 'a)) {
    all[0] = by;
}

// ---- given away

/// The name of the crate's own for the box.
#[cfg_attr(blood, blood::expose)]
pub type DynOwned = Box<dyn DynShape>;

#[cfg_attr(blood, blood::visible)]
pub fn dyn_sum(a: Box<dyn DynShape>, b: Option<Box<dyn DynShape>>) -> f64 {
    a.area() + b.map_or(0.0, |b| b.area())
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_larger(a: Box<dyn DynShape>, b: Box<dyn DynShape>) -> Box<dyn DynShape> {
    if a.area() > b.area() { a } else { b }
}

/// In what holds more than one.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_all(all: Vec<(u32, Box<dyn DynShape + Send>)>) -> f64 {
    all.iter().map(|(times, of)| f64::from(*times) * of.area()).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_list(all: Vec<Box<dyn DynShape + Send>>) -> Vec<Box<dyn DynShape + Send>> {
    all.into_iter().rev().collect()
}

/// Without a name for the box.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_shared(of: Arc<dyn DynShape>) -> f64 {
    let other = of.clone();
    of.area() + other.area()
}

/// What nothing has that borrows, and with a list of methods.
pub trait DynCounter: 'static {
    fn count(&self) -> u32;
}
impl DynCounter for DynSquare {
    fn count(&self) -> u32 {
        self.side as u32
    }
}
impl DynCounter for Box<dyn DynCounter> {
    fn count(&self) -> u32 {
        (**self).count()
    }
}
#[cfg_attr(blood, blood::expose(methods = [count], traits = [DynCounter]))]
pub type DynCounts = Box<dyn DynCounter>;

#[cfg_attr(blood, blood::visible)]
pub fn dyn_count(of: &dyn DynCounter) -> u32 {
    of.count()
}

// ---- implemented in Blood

/// Everything that a trait can ask for.
pub trait DynPlugin: Debug + Send {
    fn name(&self) -> &str;
    fn run(&mut self, text: &str, n: u32) -> Result<u32, Refused>;
    fn saved(&self, item: Item) -> std::io::Result<String>;
    /// By the trait itself.
    fn twice(&mut self, text: &str) -> Result<u32, Refused> {
        Ok(self.run(text, 1)? + self.run(text, 2)?)
    }
}

#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct DynHost {
    all: Vec<Box<dyn DynPlugin>>,
}

impl DynHost {
    pub fn new() -> DynHost {
        DynHost::default()
    }
    pub fn add(&mut self, plugin: Box<dyn DynPlugin>) {
        self.all.push(plugin);
    }
    pub fn run(&mut self, text: &str) -> Result<u32, Refused> {
        self.all.iter_mut().map(|plugin| plugin.twice(text)).sum()
    }
    /// The names, twice: what gives a text gives the same one.
    pub fn names(&self) -> Vec<String> {
        self.all.iter().map(|plugin| format!("{}{} {plugin:?}", plugin.name(), plugin.name())).collect()
    }
    pub fn save(&self, n: u64) -> std::io::Result<String> {
        self.all.iter().map(|plugin| plugin.saved(Item::new(n, "saved"))).collect()
    }
}

/// On another thread, where it ends.
#[cfg_attr(blood, blood::visible)]
pub fn dyn_moved(mut plugin: Box<dyn DynPlugin>) -> u32 {
    std::thread::spawn(move || plugin.run("moved", 3).map_or(0, |n| n)).join().unwrap()
}

// ---- iterators, readers and writers of Blood's

#[cfg_attr(blood, blood::visible)]
pub fn dyn_take(from: impl Iterator<Item = u32>, count: usize) -> Vec<u32> {
    from.take(count).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_collect<T: Clone>(from: impl Iterator<Item = T>, count: usize) -> Vec<T> {
    from.take(count).collect()
}

/// An iterator that is asked one by one where a mark picks it. Of pairs, as the box stands for every result that fits into it.
#[cfg_attr(blood, blood::expose)]
pub type DynAsked<T> = Box<dyn Iterator<Item = (T, u32)> + Send>;
#[cfg_attr(blood, blood::expose)]
pub type DynNumbers = Box<dyn Iterator<Item = i16> + Send>;

/// A list would stand for what it takes.
#[cfg_attr(blood, blood::visible(with = [first(I = _), first(I = DynNumbers)]))]
pub struct DynFirst(pub(crate) usize);

impl DynFirst {
    pub fn new(count: usize) -> DynFirst {
        DynFirst(count)
    }
    pub fn first<I: IntoIterator<Item = i16>>(&self, all: I) -> Vec<i16> {
        all.into_iter().take(self.0).collect()
    }
}

pub use std::iter::Extend;

pub struct Shelf<T>(Vec<(T, u32)>);

#[cfg_attr(blood, blood::expose(traits = [Extend], with = [fill(I = _), fill(I = DynAsked), extend(iter = _), extend(iter = DynAsked)]))]
pub type DynShelf<T> = Shelf<T>;

impl<T> Extend<(T, u32)> for Shelf<T> {
    fn extend<I: IntoIterator<Item = (T, u32)>>(&mut self, iter: I) {
        self.0.extend(iter)
    }
}

impl<T> Shelf<T> {
    pub fn new() -> Shelf<T> {
        Shelf(Vec::new())
    }
    pub fn fill<I: IntoIterator<Item = (T, u32)>>(&mut self, all: I) {
        self.0.extend(all)
    }
    pub fn into_all(self) -> Vec<(T, u32)> {
        self.0
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_read(mut from: impl Read) -> std::io::Result<String> {
    let mut text = String::new();
    from.read_to_string(&mut text)?;
    Ok(text)
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_write<W: Write>(to: &mut W, text: &str) -> std::io::Result<()> {
    to.write_all(text.as_bytes())?;
    to.flush()
}

#[cfg_attr(blood, blood::visible)]
pub fn dyn_copied(from: &mut dyn Read, to: &mut dyn Write) -> std::io::Result<u64> {
    std::io::copy(from, to)
}

// ---- types with type parameters

pub struct Stack<T> {
    all: Vec<T>,
}

#[cfg_attr(blood, blood::expose)]
pub type DynStack<T> = Stack<T>;

impl<T> Stack<T> {
    pub fn new() -> Stack<T> {
        Stack { all: Vec::new() }
    }
    pub fn push(&mut self, value: T) {
        self.all.push(value);
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
}

/// As large as it is high.
impl<T> DynShape for Stack<T> {
    fn area(&self) -> f64 {
        self.all.len() as f64
    }
    fn grow(&mut self, by: f64) {
        self.all.truncate(by as usize);
    }
}

pub struct Sorted<T> {
    all: Vec<T>,
}

#[cfg_attr(blood, blood::expose)]
pub type DynSorted<T: Ord> = Sorted<T>;

impl<T: Ord> Sorted<T> {
    pub fn new(all: Vec<T>) -> Sorted<T> {
        Sorted { all }
    }
}

/// It compares the values, which nothing but the trait asks for.
impl<T: Ord> DynShape for Sorted<T> {
    fn area(&self) -> f64 {
        self.all.iter().filter(|of| **of >= self.all[0]).count() as f64
    }
    fn grow(&mut self, _: f64) {
        self.all.sort();
    }
}
