//! What another crate of the project shares: its types are the same ones there.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// An object that says when it ends.
pub struct Thing {
    id: u32,
    ended: Arc<AtomicUsize>,
}

impl Thing {
    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn rename(&mut self, id: u32) {
        self.id = id;
    }
}

impl Drop for Thing {
    fn drop(&mut self) {
        self.ended.fetch_add(1, Ordering::Relaxed);
    }
}

/// Makes things, and counts those that have ended.
#[derive(Default)]
pub struct Watch(Arc<AtomicUsize>);

impl Watch {
    pub fn new() -> Watch {
        Watch::default()
    }

    pub fn thing(&self, id: u32) -> Thing {
        Thing { id, ended: self.0.clone() }
    }

    pub fn ended(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// `front` has this type of the standard library, too, and it is one.
pub fn half(room: NonZeroUsize) -> usize {
    room.get() / 2
}

/// With `exact`, its numbers are Rust's own.
pub struct Bag<T: Ord>(Vec<T>);

impl<T: Ord> Bag<T> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Bag(Vec::new())
    }

    pub fn add(&mut self, x: T) {
        self.0.push(x);
    }

    pub fn largest(&self) -> Option<&T> {
        self.0.iter().max()
    }
}

/// How many bytes Rust has for each value.
pub fn width<T: Ord>(_: &Bag<T>) -> usize {
    size_of::<T>()
}

#[cfg(feature = "counted")]
pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}
