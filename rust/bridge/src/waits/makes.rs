//! Started functions in which Rust makes values of Blood's by itself, on whichever thread it runs.

use super::Gate;
use std::fmt::Display;
use std::marker::PhantomData;
use std::sync::Mutex;

#[cfg_attr(blood, blood::visible)]
pub async fn made_later<T: Default>(gate: &Gate, count: u64) -> Vec<T> {
    let mut all = vec![T::default()];
    gate.pass().await;
    all.extend((1..count).map(|_| T::default()));
    all
}

/// Of two types, with a wait between them.
#[cfg_attr(blood, blood::visible)]
pub async fn pair_made_later<A: Default, B: Default>(gate: &Gate) -> (A, B) {
    let b = B::default();
    gate.pass().await;
    (A::default(), b)
}

/// What has been made at the end of a future.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct MadeLog(Mutex<Vec<String>>);

impl MadeLog {
    pub fn new() -> MadeLog {
        MadeLog::default()
    }
    pub fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

struct MakesAtEnd<'a, T: Default + Display>(&'a MadeLog, PhantomData<T>);

impl<T: Default + Display> Drop for MakesAtEnd<'_, T> {
    fn drop(&mut self) {
        self.0.0.lock().unwrap().push(T::default().to_string());
    }
}

/// Makes one when its future is dropped, also if nobody has waited for it.
#[cfg_attr(blood, blood::visible)]
pub async fn made_at_end<T: Default + Display + Send>(gate: &Gate, log: &MadeLog) -> T {
    let _end = MakesAtEnd::<T>(log, PhantomData);
    gate.pass().await;
    T::default()
}
