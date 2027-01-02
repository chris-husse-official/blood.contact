//! Closures that a call lends, in functions that can be started: then the operation has them.

use super::Gate;
use std::future::Future;

#[cfg_attr(blood, blood::visible)]
pub struct Verses(Vec<String>);

impl Verses {
    pub fn new(all: Vec<String>) -> Verses {
        Verses(all)
    }
    /// One that changes what it has.
    pub async fn each(&self, gate: &Gate, mut f: impl FnMut(&str)) -> usize {
        for verse in &self.0 {
            gate.pass().await;
            f(verse);
        }
        self.0.len()
    }
    /// Behind a `&`, next to a result that borrows from something else.
    pub async fn find(&self, gate: &Gate, f: &dyn Fn(&str) -> bool) -> Option<&str> {
        gate.pass().await;
        self.0.iter().map(|verse| &verse[..]).find(|verse| f(verse))
    }
    /// Behind a `&mut`, with an object that the operation has for itself.
    pub async fn change(&mut self, gate: &Gate, f: &mut dyn FnMut(&str) -> String) {
        gate.pass().await;
        self.0.iter_mut().for_each(|verse| *verse = f(verse));
    }
}

/// Any value comes out of one that is called once.
#[cfg_attr(blood, blood::visible)]
pub async fn once_later<R>(gate: &Gate, f: impl FnOnce() -> R) -> R {
    gate.pass().await;
    f()
}

/// A value goes through two of them, with a wait between.
#[cfg_attr(blood, blood::visible)]
pub async fn through_later<T>(gate: &Gate, value: T, f: impl Fn(T) -> T, mut g: impl FnMut(T) -> T) -> T {
    let value = f(value);
    gate.pass().await;
    g(f(value))
}

/// The closure is copied, and each of them has the same state.
#[cfg_attr(blood, blood::visible)]
pub async fn cloned_later(gate: &Gate, f: impl Fn(u64) -> u64 + Clone, g: impl FnMut() -> u64 + Clone) -> u64 {
    let (f2, mut g, mut g2) = (f.clone(), g.clone(), g);
    gate.pass().await;
    f(1) + f2(2) + g() + g2()
}

#[cfg_attr(blood, blood::visible)]
pub async fn maybe_later(gate: &Gate, f: Option<&mut dyn FnMut(u64)>) -> bool {
    gate.pass().await;
    f.map(|f| f(7)).is_some()
}

/// A closure that fails.
#[cfg_attr(blood, blood::visible)]
pub async fn tried_later(gate: &Gate, mut f: impl FnMut(u64) -> Result<u64, String>) -> Result<u64, String> {
    let mut sum = 0;
    for n in 0..4 {
        gate.pass().await;
        sum += f(n)?;
    }
    Ok(sum)
}

/// A closure that gives a future, and a future.
#[cfg_attr(blood, blood::visible)]
pub async fn awaited_later<F: Future<Output = u64>>(gate: &Gate, f: impl Fn(u64) -> F, last: impl Future<Output = u64>) -> u64 {
    let first = f(1).await;
    gate.pass().await;
    first + f(2).await + last.await
}
