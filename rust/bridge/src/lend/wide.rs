//! Objects that are aligned to more than a word: whatever holds a `u128`, a vector register or a cache line of its own.

use crate::lend::small::check;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone)]
#[repr(align(64))]
pub struct Page {
    text: String,
    sum: u128,
}

impl Page {
    pub fn new(text: &str) -> Page {
        Page { text: text.into(), sum: text.bytes().map(u128::from).sum() }
    }
    pub fn add(&mut self, text: &str) -> u64 {
        check(self);
        self.text += text;
        self.sum += text.bytes().map(u128::from).sum::<u128>();
        self.sum as u64
    }
    pub fn text(&self) -> &str {
        check(self);
        &self.text
    }
    pub fn longer<'a>(&'a self, other: &'a Page) -> &'a Page {
        check(self);
        check(other);
        if self.text.len() >= other.text.len() { self } else { other }
    }
    pub fn into_text(self) -> String {
        check(&self);
        self.text
    }
    pub fn halves(&self) -> Option<(Page, Page)> {
        check(self);
        self.text.split_once(' ').map(|(a, b)| (Page::new(a), Page::new(b)))
    }
    pub fn bits(&self) -> Bits {
        Bits { all: self.sum }
    }
}

/// Crosses in registers.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq)]
pub struct Bits {
    all: u128,
}

impl Bits {
    pub fn new(low: u64, high: u64) -> Bits {
        Bits { all: u128::from(high) << 64 | u128::from(low) }
    }
    pub fn high(&self) -> u64 {
        check(self);
        (self.all >> 64) as u64
    }
    pub fn plus(self, other: &Bits) -> Option<Bits> {
        check(&self);
        check(other);
        self.all.checked_add(other.all).map(|all| Bits { all })
    }
    pub fn row(self) -> Row {
        Row { bits: [self; 3] }
    }
}

/// Has too many words for that.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Row {
    bits: [Bits; 3],
}

impl Row {
    pub fn with(self, at: usize, bits: Bits) -> Row {
        check(&self);
        let mut row = self;
        row.bits[at] = bits;
        row
    }
    pub fn at(&self, at: usize) -> Bits {
        check(self);
        self.bits[at]
    }
}

pub struct Stack<T> {
    mark: u128,
    items: Vec<T>,
}

#[cfg_attr(blood, blood::expose)]
pub type Pile<T> = Stack<T>;

impl<T> Stack<T> {
    pub fn new() -> Stack<T> {
        Stack { mark: 7, items: Vec::new() }
    }
    pub fn push(&mut self, item: T) {
        check(self);
        self.items.push(item);
    }
    pub fn pop(&mut self) -> Option<T> {
        check(self);
        assert_eq!(self.mark, 7);
        self.items.pop()
    }
}

/// What a closure of Blood's gets and gives.
#[cfg_attr(blood, blood::visible)]
pub fn paged(text: &str, turn: impl Fn(Page) -> Page) -> String {
    let page = turn(Page::new(text));
    check(&page);
    page.text
}

#[cfg_attr(blood, blood::visible)]
pub fn added(row: &Row, by: impl Fn(Bits) -> u64) -> u64 {
    row.bits.iter().map(|bits| by(*bits)).sum()
}
