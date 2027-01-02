//! A `&mut` of data: Rust changes a copy, and Blood gets that back at the end of the call.

use std::collections::BTreeMap;
use std::time::Duration;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChangedPoint {
    pub x: i32,
    pub y: f64,
}

impl ChangedPoint {
    pub fn shift(&mut self, by: i32) -> i32 {
        self.x += by;
        self.y *= 2.0;
        self.x
    }
}

#[cfg_attr(blood, blood::visible)]
#[derive(Debug, PartialEq)]
pub enum ChangedState {
    Idle,
    Busy { since: u64, part: Option<ChangedPoint> },
}

/// Data of any size.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug, PartialEq)]
pub struct ChangedNote {
    pub title: String,
    pub lines: Vec<String>,
}

impl ChangedNote {
    pub fn add(&mut self, line: &str) -> Result<usize, String> {
        self.lines.push(line.to_string());
        if line.is_empty() { Err("empty".into()) } else { Ok(self.lines.len()) }
    }
}

#[cfg_attr(blood, blood::visible)]
pub enum ChangedTree {
    Leaf,
    Both(Box<ChangedTree>, Box<ChangedTree>),
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_numbers(a: &mut u8, b: &mut f64, c: &mut bool, d: &mut usize, e: &mut char) -> u8 {
    *b += *a as f64;
    *a += 1;
    *c = !*c;
    *d -= 1;
    *e = e.to_ascii_uppercase();
    *a
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_state(state: &mut ChangedState, now: u64) -> bool {
    let was_idle = *state == ChangedState::Idle;
    *state = if was_idle { ChangedState::Busy { since: now, part: Some(ChangedPoint { x: 1, y: 2.0 }) } } else { ChangedState::Idle };
    was_idle
}

/// More words than a call has parameters for, and types of std.
#[cfg_attr(blood, blood::visible)]
pub fn changed_parts(a: &mut [u32; 6], b: &mut (i8, bool), c: &mut Option<u16>, d: &mut Duration) {
    a.reverse();
    *b = (-b.0, !b.1);
    *c = c.take().map_or(Some(5), |_| None);
    *d *= 2;
}

/// Two that cross as streams, with a list and a result that are streams as well.
#[cfg_attr(blood, blood::visible)]
pub fn changed_notes(note: &mut ChangedNote, all: &mut Vec<ChangedNote>, names: &mut BTreeMap<String, u32>, times: usize) -> Vec<String> {
    let old = std::mem::replace(note, ChangedNote { title: "new".into(), lines: vec![] });
    *names.entry(old.title.clone()).or_insert(0) += 1;
    let lines = (0..times).flat_map(|_| old.lines.clone()).collect();
    all.push(old);
    lines
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_tree(tree: &mut ChangedTree) {
    let old = std::mem::replace(tree, ChangedTree::Leaf);
    *tree = ChangedTree::Both(Box::new(old), Box::new(ChangedTree::Leaf));
}

/// The result is a copy of what it borrows from the argument.
#[cfg_attr(blood, blood::visible)]
pub fn changed_longest(all: &mut Vec<u32>) -> Option<&u32> {
    all.sort();
    all.last()
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_or_panics(note: &mut ChangedNote, at: &mut u32) {
    note.lines.clear();
    *at += 1;
    assert!(*at < 10, "too far");
}

/// An object of which Blood has the bytes is in the data as they are.
#[derive(Clone, Copy)]
#[cfg_attr(blood, blood::visible)]
pub struct ChangedBits(u32);

impl ChangedBits {
    pub fn new(bits: u32) -> ChangedBits {
        ChangedBits(bits)
    }

    pub fn bits(&self) -> u32 {
        self.0
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_bits(all: &mut Vec<ChangedBits>) {
    for bits in all.iter_mut() {
        bits.0 *= 2;
    }
    all.push(ChangedBits(1));
}

#[cfg_attr(blood, blood::expose)]
pub type ChangedSort = Box<dyn Fn(&mut Vec<String>)>;

/// A closure of Rust's that Blood calls.
#[cfg_attr(blood, blood::visible)]
pub fn changed_sort() -> ChangedSort {
    Box::new(|all| all.sort())
}
