//! Objects of Rust as values in Rust's containers.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How many connections it has open.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Meter {
    open: Arc<AtomicU64>,
}

impl Meter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&self) -> u64 {
        self.open.load(Ordering::SeqCst)
    }

    pub fn connect(&self, id: u64) -> Conn {
        self.open.fetch_add(1, Ordering::SeqCst);
        Conn { id, sent: Vec::new(), open: self.open.clone() }
    }
}

/// Something that must be closed once, and that has no copies.
#[cfg_attr(blood, blood::visible)]
pub struct Conn {
    id: u64,
    sent: Vec<String>,
    open: Arc<AtomicU64>,
}

impl Conn {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn send(&mut self, text: &str) -> u64 {
        self.sent.push(text.into());
        self.sent.len() as u64
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        // One that is dropped twice would show as a number below zero.
        self.open.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).expect("it is open");
    }
}

/// Copies its values, so they have to be ones that can be copied.
#[cfg_attr(blood, blood::visible)]
pub fn repeated<T: Clone>(value: T, count: usize) -> crate::Queue<T> {
    std::iter::repeat_n(value, count).collect()
}

/// Panics with a queue and a value in its hands, and catches that itself.
#[cfg_attr(blood, blood::visible)]
pub fn caught<T>(queue: crate::Queue<T>, value: T) -> bool {
    let all = (queue, value);
    // Where a panic ends the program, there is none to catch.
    if cfg!(panic = "abort") {
        return true;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let (mut queue, value) = all;
        queue.push_back(value);
        std::panic::panic_any(queue.len());
    }))
    .is_err()
}

/// Rust lets one thread at a time have it, but not share it: a container of Blood's values needs both.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Tally(std::cell::Cell<u64>);

impl Tally {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> u64 {
        self.0.replace(self.0.get() + 1)
    }
}
