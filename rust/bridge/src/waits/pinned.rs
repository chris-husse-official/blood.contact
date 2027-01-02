//! What is pinned, and what is asked until it is ready.

use super::Gate;
use std::marker::PhantomPinned;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

/// Nothing in it minds being moved.
#[cfg_attr(blood, blood::visible)]
pub struct Belt<T: Unpin> {
    all: Vec<T>,
    asked: u64,
}

impl<T: Unpin> Belt<T> {
    pub fn new() -> Belt<T> {
        Belt { all: Vec::new(), asked: 0 }
    }
    pub fn put(mut self: Pin<&mut Self>, one: T) -> u64 {
        self.all.push(one);
        self.all.len() as u64
    }
    pub fn first(self: Pin<&Self>) -> Option<&T> {
        self.get_ref().all.first()
    }
    pub fn take_last(self: Pin<Box<Self>>) -> Option<T> {
        Pin::into_inner(self).all.pop()
    }
    pub fn asked(&self) -> u64 {
        self.asked
    }
    /// Ready the second time that it is asked.
    pub fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<T>> {
        self.asked += 1;
        if self.asked % 2 == 1 {
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        Poll::Ready(self.all.pop())
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Reel {
    bytes: Vec<u8>,
}

impl Reel {
    pub fn new(bytes: &[u8]) -> Reel {
        Reel { bytes: bytes.to_vec() }
    }
    pub fn left(&self) -> u64 {
        self.bytes.len() as u64
    }
    pub fn pinned(&mut self) -> Pin<&mut Self> {
        Pin::new(self)
    }
    pub fn pinned_if(&mut self, is_there: bool) -> Option<Pin<&mut Self>> {
        is_there.then(|| Pin::new(self))
    }
    pub fn looked_at(&self, is_there: bool) -> Result<Pin<&Self>, String> {
        if is_there { Ok(Pin::new(self)) } else { Err("not there".into()) }
    }
    /// As `AsyncRead::poll_read` of the crate `futures`. What it has read also goes to `copy`.
    pub fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        gate: &Gate,
        into: &mut [u8],
        copy: Option<Pin<&mut Reel>>,
    ) -> Poll<Result<u64, String>> {
        ready!(gate.poll_pass(context));
        if self.bytes.is_empty() {
            return Poll::Ready(Err("at the end".into()));
        }
        let count = into.len().min(self.bytes.len());
        let read: Vec<u8> = self.bytes.drain(..count).collect();
        into[..count].copy_from_slice(&read);
        if let Some(mut copy) = copy {
            copy.bytes.extend(read);
        }
        Poll::Ready(Ok(count as u64))
    }
    /// What it gives borrows from what it is lent once.
    pub fn poll_rest<'a>(&'a self, context: &mut Context<'_>, gate: &Gate) -> Poll<&'a [u8]> {
        gate.poll_pass(context).map(|_| &self.bytes[..])
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn wound(reel: Pin<Box<Reel>>, other: Option<Pin<Box<Reel>>>) -> Pin<Box<Reel>> {
    let mut reel = reel;
    reel.bytes.extend(other.into_iter().flat_map(|other| other.bytes.clone()));
    reel
}

/// Knows where it is once it has been pinned, and must never be moved after that.
#[cfg_attr(blood, blood::visible)]
pub struct Coil {
    at: *const Coil,
    turns: u64,
    _pinned: PhantomPinned,
}

unsafe impl Send for Coil {}

impl Coil {
    pub fn new(turns: u64) -> Coil {
        Coil { at: std::ptr::null(), turns, _pinned: PhantomPinned }
    }
    /// Whether it still is where it was the first time.
    pub fn turn(self: Pin<&mut Self>) -> bool {
        // Nothing is moved.
        let coil = unsafe { self.get_unchecked_mut() };
        coil.turns += 1;
        if coil.at.is_null() {
            coil.at = coil;
        }
        std::ptr::eq(coil.at, coil)
    }
    pub fn turns(self: Pin<&Self>) -> &u64 {
        &self.get_ref().turns
    }
    pub fn poll_turn(self: Pin<&mut Self>, context: &mut Context<'_>, gate: &Gate) -> Poll<bool> {
        gate.poll_pass(context).map(|_| self.turn())
    }
    pub fn end(self: Pin<Box<Self>>) -> u64 {
        self.turns
    }
}

#[cfg_attr(blood, blood::expose)]
pub type PinnedCoil = Pin<Box<Coil>>;

#[cfg_attr(blood, blood::visible)]
pub fn turn_twice(mut coil: Pin<&mut Coil>, other: Pin<&Coil>) -> bool {
    coil.as_mut().turn() && coil.turn() && other.turns > 0
}

#[cfg_attr(blood, blood::visible)]
pub fn pinned_coil(coil: Coil) -> Pin<Box<Coil>> {
    Box::pin(coil)
}
