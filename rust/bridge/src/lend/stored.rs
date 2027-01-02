//! Calls that leave in one argument what another one borrows, and lifetimes that outlive others.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Keeps texts that stay where they are.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Notes<'a> {
    all: Vec<&'a str>,
}

/// Something that borrows, to be given away.
#[cfg_attr(blood, blood::visible)]
pub struct Remark<'a>(&'a str);

#[cfg_attr(blood, blood::visible)]
pub fn remark(text: &str) -> Remark<'_> {
    Remark(text)
}

/// The note that did not fit, with the number of those that did.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug, PartialEq)]
pub struct NotesFull {
    pub most: usize,
}

impl<'a> Notes<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, text: &'a str) {
        self.all.push(text);
    }
    pub fn add_remark(&mut self, remark: Remark<'a>) {
        self.all.push(remark.0);
    }
    pub fn add_some(&mut self, text: Option<&'a str>) -> bool {
        self.all.extend(text);
        text.is_some()
    }
    /// Gives itself back, as a builder does.
    pub fn with(&mut self, text: &'a str) -> &mut Self {
        self.all.push(text);
        self
    }
    /// The text is there although the call fails.
    pub fn add_then_fail(&mut self, text: &'a str) -> Result<usize, NotesFull> {
        self.all.push(text);
        Err(NotesFull { most: self.all.len() })
    }
    /// Each has all of both after that.
    pub fn share(&mut self, other: &mut Notes<'a>) {
        let own = self.all.len();
        self.all.extend(&other.all);
        other.all.extend(&self.all[..own]);
    }
    /// What `from` has lives longer than this.
    pub fn copy_from<'b: 'a>(&mut self, from: &Notes<'b>) {
        self.all.extend(&from.all);
    }
    /// The old one, or this one if there was none.
    pub fn replace_first(&mut self, text: &'a str) -> &'a str {
        match self.all.first_mut() {
            Some(first) => std::mem::replace(first, text),
            None => text,
        }
    }
    pub fn first(&self) -> Option<&'a str> {
        self.all.first().copied()
    }
    pub fn joined(&self) -> String {
        self.all.join(" ")
    }
}

/// Counts what has been rung, from wherever it is.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Bell(AtomicUsize);

impl Bell {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn rung(&self) -> usize {
        self.0.load(Relaxed)
    }
    pub(super) fn counter(&self) -> &AtomicUsize {
        &self.0
    }
}

/// Keeps objects that stay where they are, and uses them when it ends, too.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Bells<'a> {
    all: Vec<&'a Bell>,
}

impl<'a> Bells<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, bell: &'a Bell) -> usize {
        self.all.push(bell);
        self.all.len() - 1
    }
    pub fn ring(&self) {
        self.all.iter().for_each(|bell| _ = bell.0.fetch_add(1, Relaxed));
    }
}

impl Drop for Bells<'_> {
    fn drop(&mut self) {
        self.ring();
    }
}

/// A `&` is enough to pin something to it.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Pins<'a>(RefCell<Vec<&'a str>>);

impl<'a> Pins<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn pin(&self, text: &'a str) -> usize {
        self.0.borrow_mut().push(text);
        self.0.borrow().len()
    }
    pub fn joined(&self) -> String {
        self.0.borrow().join(" ")
    }
}

/// The same for several threads.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct SharedPins<'a> {
    last: Mutex<Option<&'a str>>,
}

impl<'a> SharedPins<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn swap(&self, text: &'a str) -> Option<&'a str> {
        self.last.lock().unwrap().replace(text)
    }
    pub fn last(&self) -> Option<&'a str> {
        *self.last.lock().unwrap()
    }
}

/// The same by a function, which is not one of the object.
#[cfg_attr(blood, blood::visible)]
pub fn pin_both<'a>(one: &Pins<'a>, two: &Pins<'a>, text: &'a str) {
    one.pin(text);
    two.pin(text);
}

/// A container of borrows from Blood.
#[cfg_attr(blood, blood::expose(methods = [new, insert, contains, len, first, remove]))]
pub type TextSet<'a> = BTreeSet<&'a str>;

/// One lifetime outlives the other, and the result has the shorter one.
#[cfg_attr(blood, blood::visible)]
pub fn longer_of<'a, 'b: 'a>(x: &'a str, y: &'b str) -> &'a str {
    if y.len() > x.len() { y } else { x }
}

/// Only the second can be the result.
#[cfg_attr(blood, blood::visible)]
pub fn second_of<'a, 'b>(x: &'a str, y: &'b str) -> &'b str
where
    'b: 'a,
{
    if x.is_empty() { &y[..0] } else { y }
}

/// Keeps what nobody else may use, not even to read.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Tuners<'a>(Vec<&'a mut Bell>);

impl<'a> Tuners<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, bell: &'a mut Bell) {
        self.0.push(bell);
    }
    pub fn tune(&mut self, rung: usize) {
        self.0.iter_mut().for_each(|bell| *bell.0.get_mut() = rung);
    }
}
