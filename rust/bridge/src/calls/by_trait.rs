//! Parameters with a trait of the crate's own that every closure has.

use crate::calls::Item;
use std::fmt::Display;

/// What stands for a word.
pub trait Substitute {
    fn put(&mut self, word: &Word<'_>, to: &mut String);
}

/// A type that borrows, and that the closure gets a borrow of.
#[cfg_attr(blood, blood::visible)]
pub struct Word<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Word<'t> {
    pub fn text(&self) -> &'t str {
        self.text
    }
    pub fn at(&self) -> usize {
        self.at
    }
}

impl Substitute for &str {
    fn put(&mut self, _: &Word<'_>, to: &mut String) {
        *to += self;
    }
}

impl<F: FnMut(&Word<'_>) -> T, T: AsRef<str>> Substitute for F {
    fn put(&mut self, word: &Word<'_>, to: &mut String) {
        *to += self(word).as_ref();
    }
}

pub struct Words<S>(S);

#[cfg_attr(blood, blood::expose(with = [change(by = _), change(by = FnMut)]))]
pub type Sentence = Words<String>;

impl Words<String> {
    pub fn new(text: &str) -> Self {
        Words(text.into())
    }
    pub fn change(&self, mut by: impl Substitute) -> String {
        let mut to = String::new();
        for (at, text) in self.0.split(' ').enumerate() {
            by.put(&Word { text, at }, &mut to);
        }
        to
    }
}

/// Nothing but a closure has this one, so no mark has to say it. Rust keeps it.
pub trait Job: Send {
    fn run(self: Box<Self>, n: u64) -> u64;
}

impl<F: FnOnce(u64) -> u64 + Send + 'static> Job for F {
    fn run(self: Box<Self>, n: u64) -> u64 {
        self(n)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn by_trait_run(job: impl Job + 'static, n: u64) -> u64 {
    let job: Box<dyn Job> = Box::new(job);
    if cfg!(target_arch = "wasm32") { job.run(n) } else { std::thread::spawn(move || job.run(n)).join().unwrap() }
}

/// A trait with an argument, and one that asks for another.
pub trait Handle<A> {
    fn handle(&self, a: A) -> u64;
}
pub trait HandleItem {
    fn handle_item(&self, item: Item) -> u64;
}
impl<A, F: Fn(A) -> u64> Handle<A> for F {
    fn handle(&self, a: A) -> u64 {
        self(a)
    }
}
impl<H: Handle<Item>> HandleItem for H {
    fn handle_item(&self, item: Item) -> u64 {
        self.handle(item)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn by_trait_twice(f: &impl HandleItem) -> u64 {
    f.handle_item(Item::new(3, "a")) + f.handle_item(Item::new(4, "b"))
}

/// A closure that has another trait as well, which all closures have.
pub trait Named {
    fn named(&self) -> &'static str {
        "named"
    }
}
impl<F: Fn(u64) -> u64> Named for F {}

#[cfg_attr(blood, blood::visible)]
pub fn by_trait_also(f: impl Fn(u64) -> u64 + Named, of: impl Display) -> String {
    format!("{} {of} {}", f.named(), f(2))
}
