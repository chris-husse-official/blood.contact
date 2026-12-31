//! An object to count: each has to end once.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How many tokens there are.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Mint(Arc<AtomicU64>);

impl Mint {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn out(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }

    pub fn token(&self, id: u64) -> Token {
        self.0.fetch_add(1, Ordering::SeqCst);
        Token { id, out: self.0.clone() }
    }
}

/// Has no copies.
#[cfg_attr(blood, blood::visible)]
pub struct Token {
    id: u64,
    out: Arc<AtomicU64>,
}

impl Token {
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl Drop for Token {
    fn drop(&mut self) {
        // One that is dropped twice would show as a number below zero.
        self.out.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).expect("it is out");
    }
}
