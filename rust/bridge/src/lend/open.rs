//! Structs that borrow and whose fields are all public: Blood makes one from its fields, and reads them.

use std::cell::Cell;

/// A text that stands for itself, as regex has one.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug)]
pub struct Quoted<'a>(pub &'a str);

impl Quoted<'_> {
    pub fn written(&self) -> String {
        format!("{:?}", self.0)
    }
}

/// Anything that says what to write.
pub trait Written {
    fn write(self) -> String;
}

impl Written for &str {
    fn write(self) -> String {
        self.into()
    }
}

impl Written for Quoted<'_> {
    fn write(self) -> String {
        self.written()
    }
}

/// Writes everything some times.
pub struct Pen<N> {
    times: N,
}

#[cfg_attr(blood, blood::expose(with = [write(W = &str), write(W = Quoted)]))]
pub type OpenPen = Pen<usize>;

impl<N: Copy + Into<usize>> Pen<N> {
    pub fn write<W: Written>(&self, what: W) -> String {
        what.write().repeat(self.times.into())
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn open_pen(times: usize) -> Pen<usize> {
    Pen { times }
}

/// Stays in Rust, and is lent.
#[cfg_attr(blood, blood::visible)]
pub struct OpenBook {
    title: String,
    read: Cell<u32>,
}

impl OpenBook {
    pub fn new(title: &str) -> Self {
        OpenBook { title: title.into(), read: Cell::new(0) }
    }
    pub fn title(&self) -> &str {
        self.read.set(self.read.get() + 1);
        &self.title
    }
    pub fn read(&self) -> u32 {
        self.read.get()
    }
}

/// Borrows from several, each for a time of its own.
#[cfg_attr(blood, blood::visible)]
pub struct OpenPlace<'b, 'n> {
    pub book: &'b OpenBook,
    pub note: Option<&'n str>,
    pub pages: &'n [u32],
    pub at: usize,
    /// Goes along into Rust.
    pub quoted: Quoted<'n>,
}

impl<'b> OpenPlace<'b, '_> {
    pub fn page(&self) -> Option<u32> {
        self.pages.get(self.at).copied()
    }
    /// Has the name of a field, and is what Blood gets.
    pub fn at(&self) -> u64 {
        self.at as u64 + 1
    }
    pub fn into_book(self) -> &'b OpenBook {
        self.book
    }
}

/// Rust may copy it.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct OpenPair<'a> {
    pub left: &'a str,
    pub right: &'a str,
}
