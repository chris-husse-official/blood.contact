//! Containers of libraries, each for any type of Blood.

use std::hash::Hash;
use std::task::{Context, Poll, Waker};

/// Four values are in the container itself, and more of them in the heap.
#[cfg_attr(blood, blood::expose)]
pub type Few<T> = smallvec::SmallVec<[T; 4]>;

/// Has room for eight, and never more.
#[cfg_attr(blood, blood::expose)]
pub type AtMost<T> = arrayvec::ArrayVec<T, 8>;

#[cfg_attr(blood, blood::expose)]
pub type Sender<T> = crossbeam_channel::Sender<T>;

#[cfg_attr(blood, blood::expose)]
pub type Receiver<T> = crossbeam_channel::Receiver<T>;

/// Why `try_recv` gives nothing.
#[cfg_attr(blood, blood::expose)]
pub use crossbeam_channel::TryRecvError as Nothing;

/// No future here ever has to be asked twice: what waits is the thread.
#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => unreachable!("nobody would wake the thread"),
    }
}

/// The next value, and `None` if there is no sender any more. The thread waits, so this is `async` for Blood: its pool gets
/// another thread meanwhile.
#[cfg_attr(blood, blood::visible)]
pub async fn receive<T>(from: &Receiver<T>) -> Option<T> {
    from.recv().ok()
}

#[cfg_attr(blood, blood::visible)]
pub fn bounded<T>(room: usize) -> (Sender<T>, Receiver<T>) {
    crossbeam_channel::bounded(room)
}

/// Threads share it, and `get` gives a copy.
#[cfg_attr(blood, blood::expose(methods = [new, insert, get, remove, len, contains_key]))]
pub type Cache<K: Hash + Eq, V: Clone> = quick_cache::sync::Cache<K, V>;
