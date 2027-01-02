//! What the mark says a parameter is: a type of Rust for generic code of another crate, a tuple, the length of an array.

use std::sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}};
pub use std::convert::From;

/// A time that only Rust looks into, and that says how many of it there are.
#[derive(PartialEq, PartialOrd)]
#[cfg_attr(blood, blood::visible)]
pub struct Tick(u64, Counted);

/// Is one of those that the counter counts.
pub struct Counted(Arc<AtomicU64>);

impl Counted {
    pub fn new(by: &Ticks) -> Counted {
        by.0.fetch_add(1, Relaxed);
        Counted(by.0.clone())
    }
}

impl Clone for Counted {
    fn clone(&self) -> Self {
        self.0.fetch_add(1, Relaxed);
        Counted(self.0.clone())
    }
}

impl PartialEq for Counted {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl PartialOrd for Counted {
    fn partial_cmp(&self, _: &Self) -> Option<std::cmp::Ordering> {
        Some(std::cmp::Ordering::Equal)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Ticks(Arc<AtomicU64>);

impl Ticks {
    pub fn new() -> Ticks {
        Ticks(Arc::default())
    }

    pub fn tick(&self, at: u64) -> Tick {
        Tick(at, Counted::new(self))
    }

    pub fn alive(&self) -> u64 {
        self.0.load(Relaxed)
    }
}

impl Tick {
    pub fn at(&self) -> u64 {
        self.0
    }
}

#[cfg_attr(blood, blood::expose)]
pub type TickSlot = plainlib::Slot<Tick>;
#[cfg_attr(blood, blood::expose)]
pub type AnySlot<T> = plainlib::Slot<T>;

#[cfg_attr(blood, blood::expose(with = [no_value(T = _), no_value(T = Tick)]))]
pub use plainlib::no_value;
#[cfg_attr(blood, blood::expose(with = [with_value(T = _), with_value(T = Tick)]))]
pub use plainlib::with_value;
#[cfg_attr(blood, blood::expose(with = [greater(T = Tick)]))]
pub use plainlib::greater;

/// What the code of a module gets and gives.
pub trait Wasm: Sized {
    fn flat(self) -> Vec<u64>;
    fn back(flat: &[u64]) -> Self;
}

impl Wasm for () {
    fn flat(self) -> Vec<u64> {
        Vec::new()
    }
    fn back(_: &[u64]) -> Self {}
}

impl Wasm for u32 {
    fn flat(self) -> Vec<u64> {
        vec![self.into()]
    }
    fn back(flat: &[u64]) -> Self {
        flat.iter().sum::<u64>() as u32
    }
}

impl Wasm for (u32, u64) {
    fn flat(self) -> Vec<u64> {
        vec![self.0.into(), self.1]
    }
    fn back(flat: &[u64]) -> Self {
        (flat.len() as u32, flat.iter().sum())
    }
}

impl Wasm for (u32, String) {
    fn flat(self) -> Vec<u64> {
        vec![self.0.into(), self.1.len() as u64]
    }
    fn back(flat: &[u64]) -> Self {
        (flat.len() as u32, format!("{flat:?}"))
    }
}

pub struct Module<T> {
    state: T,
}

#[cfg_attr(blood, blood::expose(with = [
    call(P = (u32, u64), R = (u32, String)), call(P = (), R = u32), call(P = (u32, String), R = u32), call(P = (u32, u64), R = ()),
    call_all(P = (u32, String)), call_with(P = (u32, String)),
]))]
pub type WasmModule<T> = Module<T>;

impl<T> Module<T> {
    pub fn new(state: T) -> Self {
        Module { state }
    }

    pub fn call<P: Wasm, R: Wasm>(&self, params: P) -> R {
        R::back(&params.flat())
    }

    pub fn call_all<P: Wasm>(&self, all: Vec<P>) -> Vec<P> {
        all.into_iter().map(|p| P::back(&p.flat())).collect()
    }

    pub fn call_with<P: Wasm>(&self, given: Option<P>, f: impl Fn(P) -> P) -> Option<P> {
        given.map(|p| f(P::back(&p.flat())))
    }
}

pub struct Few<T>(Vec<T>);

// The wrappers name it.
pub use std::convert::TryFrom;

#[cfg_attr(blood, blood::expose(traits = [From, TryFrom], with = [from(N = 0), from(N = 2), from(N = 3)]))]
pub type FewOf<T> = Few<T>;

impl<T, const N: usize> From<[T; N]> for Few<T> {
    fn from(all: [T; N]) -> Self {
        Few(all.into())
    }
}

impl<T> From<Vec<T>> for Few<T> {
    fn from(all: Vec<T>) -> Self {
        Few(all)
    }
}

/// What is given says which of the impls is meant: a slice here, and no `&Vec<T>`.
impl<T: Clone> TryFrom<&[T]> for Few<T> {
    type Error = String;

    fn try_from(all: &[T]) -> Result<Self, String> {
        if all.len() > 3 { Err(format!("{} are not few", all.len())) } else { Ok(Few(all.to_vec())) }
    }
}

impl<T> Few<T> {
    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn last(&mut self) -> Option<T> {
        self.0.pop()
    }
}

/// Its type calls a parameter of its own as the method does.
#[cfg_attr(blood, blood::expose(methods = [put, count_of]))]
pub type Both<U> = Pile<U>;

pub struct Pile<T>(Vec<T>);

#[cfg_attr(blood, blood::visible)]
pub fn both_new<U>() -> Both<U> {
    Pile(Vec::new())
}

impl<T> Pile<T> {
    /// Gives `other` back.
    pub fn put<U>(&mut self, value: T, other: U) -> (usize, U) {
        self.0.push(value);
        (self.0.len(), other)
    }

    pub fn count_of<U: PartialEq>(&self, like: U, all: Vec<U>) -> usize {
        self.0.len() * all.iter().filter(|one| **one == like).count()
    }
}
