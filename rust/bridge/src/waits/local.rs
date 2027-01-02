//! Futures that are not `Send`: each stays on the thread that has started it.

use super::Gate;
use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};

/// Shared by all who work at it, on one thread.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Default)]
pub struct SlipDesk(Rc<Slips>);

#[derive(Default)]
struct Slips {
    all: RefCell<Vec<String>>,
    taker: RefCell<Option<Waker>>,
    at_work: Cell<u32>,
}

struct AtWork(SlipDesk);

impl AtWork {
    fn new(desk: &SlipDesk) -> AtWork {
        desk.0.at_work.set(desk.0.at_work.get() + 1);
        AtWork(desk.clone())
    }
}

impl Drop for AtWork {
    fn drop(&mut self) {
        self.0.0.at_work.set(self.0.0.at_work.get() - 1);
    }
}

impl SlipDesk {
    pub fn new() -> SlipDesk {
        SlipDesk::default()
    }
    pub fn at_work(&self) -> u32 {
        self.0.at_work.get()
    }
    pub fn put(&self, slip: String) {
        self.0.all.borrow_mut().push(slip);
        if let Some(taker) = self.0.taker.take() {
            taker.wake();
        }
    }
    /// Puts one when the gate is open.
    pub async fn put_later(&self, gate: &Gate, slip: String) -> u64 {
        let _at_work = AtWork::new(self);
        let passed = gate.pass().await;
        self.put(slip);
        passed
    }
    /// Waits until somebody has put one.
    pub async fn take(&self) -> String {
        let _at_work = AtWork::new(self);
        poll_fn(|context| match self.0.all.borrow_mut().pop() {
            Some(slip) => Poll::Ready(slip),
            None => {
                *self.0.taker.borrow_mut() = Some(context.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
    /// Changes the desk that it is given, and lends nothing.
    pub async fn move_to(&mut self, gate: &Gate, other: &SlipDesk) -> u32 {
        gate.pass().await;
        self.0 = other.0.clone();
        self.at_work()
    }
}

/// Only the future is not `Send`: nothing in the signature says so.
#[cfg_attr(blood, blood::visible)]
pub async fn held_back<T: 'static>(gate: &Gate, value: T) -> Option<T> {
    let value = Rc::new(value);
    let same = value.clone();
    gate.pass().await;
    drop(value);
    Rc::into_inner(same)
}

/// What comes out is not `Send`.
#[cfg_attr(blood, blood::visible)]
pub async fn desk_later(gate: &Gate) -> SlipDesk {
    gate.pass().await;
    SlipDesk::new()
}

#[cfg_attr(blood, blood::visible)]
pub async fn local_panics(gate: &Gate) -> u64 {
    let held = Rc::new(1);
    gate.pass().await;
    panic!("behind the gate, with {held}")
}

/// A closure that says nothing about threads.
#[cfg_attr(blood, blood::visible)]
pub async fn asked_later(gate: &Gate, ask: impl Fn(u64) -> u64 + 'static) -> u64 {
    gate.pass().await;
    ask(ask(1))
}
