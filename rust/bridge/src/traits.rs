//! What a type gets from its traits, and what stands beside its methods: texts of `{:?}`, copies into a place, constants.

use std::fmt::{self, Debug};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Says what it is in a way of its own, as nothing else does.
#[cfg_attr(blood, blood::visible)]
pub struct TraitSecret {
    word: String,
}

impl TraitSecret {
    pub fn new(word: &str) -> TraitSecret {
        TraitSecret { word: word.to_string() }
    }
}

impl Debug for TraitSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TraitSecret({} letters)", self.word.len())
    }
}

/// Plain data, whose text Rust writes.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub struct TraitSpot {
    pub x: i32,
    pub label: Option<u8>,
}

#[cfg_attr(blood, blood::expose(methods = [new, push_back, to_debug, len, clone_from, duplicate]))]
pub type TraitRow<T: Debug> = std::collections::VecDeque<T>;

/// Counts how many of its parts there are. One that gets the content of another keeps its room and ends what was in it.
#[cfg_attr(blood, blood::visible)]
pub struct TraitShelf {
    parts: Vec<TraitPart>,
    copied_into: u64,
}

struct TraitPart(Arc<AtomicU64>);

impl TraitPart {
    fn new(count: &Arc<AtomicU64>) -> TraitPart {
        count.fetch_add(1, Ordering::Relaxed);
        TraitPart(count.clone())
    }
}

impl Drop for TraitPart {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// How many parts there are at the moment.
#[cfg_attr(blood, blood::visible)]
pub struct TraitPartCount(Arc<AtomicU64>);

impl TraitPartCount {
    pub fn new() -> TraitPartCount {
        TraitPartCount(Arc::new(AtomicU64::new(0)))
    }
    pub fn get(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
    pub fn shelf(&self, parts: u64) -> TraitShelf {
        TraitShelf { parts: (0..parts).map(|_| TraitPart::new(&self.0)).collect(), copied_into: 0 }
    }
}

impl TraitShelf {
    pub fn copied_into(&self) -> u64 {
        self.copied_into
    }
    pub fn len(&self) -> u64 {
        self.parts.len() as u64
    }
}

impl Clone for TraitShelf {
    fn clone(&self) -> TraitShelf {
        TraitShelf { parts: self.parts.iter().map(|part| TraitPart::new(&part.0)).collect(), copied_into: 0 }
    }
    fn clone_from(&mut self, source: &TraitShelf) {
        self.parts.clear();
        self.parts.extend(source.parts.iter().map(|part| TraitPart::new(&part.0)));
        self.copied_into += 1;
    }
}

/// Borrows a text, and another one after a `clone_from`.
#[cfg_attr(blood, blood::visible)]
pub struct TraitLabel<'a> {
    text: &'a str,
}

impl<'a> TraitLabel<'a> {
    pub const NONE: TraitLabel<'a> = TraitLabel { text: "none" };
    pub fn new(text: &'a str) -> TraitLabel<'a> {
        TraitLabel { text }
    }
    pub fn text(&self) -> &'a str {
        self.text
    }
}

impl Clone for TraitLabel<'_> {
    fn clone(&self) -> Self {
        TraitLabel { text: self.text }
    }
    fn clone_from(&mut self, source: &Self) {
        self.text = source.text;
    }
}
