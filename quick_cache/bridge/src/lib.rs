//! `quick_cache` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! The line `By hand:` names the entry in `gaps.toml` that says why `blood::expose` does not do it.

pub mod sync;
pub mod unsync;

use std::hash::Hash;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use upstream::Weighter;

#[cfg_attr(blood, blood::expose)]
pub type DefaultHashBuilder = upstream::DefaultHashBuilder;
#[cfg_attr(blood, blood::expose)]
pub use upstream::MemoryUsed;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Options;
#[cfg_attr(blood, blood::expose)]
pub use upstream::OptionsBuilder;
#[cfg_attr(blood, blood::expose)]
pub use upstream::UnitWeighter;

/// A `Weighter` that asks a closure.
pub struct ByClosure<K, V>(Arc<dyn Fn(&K, &V) -> u64 + Send + Sync>);

#[cfg_attr(blood, blood::expose)]
pub type ClosureWeighter<K: Hash + Eq, V> = ByClosure<K, V>;

impl<K, V> Clone for ByClosure<K, V> {
    fn clone(&self) -> Self {
        ByClosure(self.0.clone())
    }
}

impl<K, V> Weighter<K, V> for ByClosure<K, V> {
    fn weight(&self, key: &K, value: &V) -> u64 {
        (self.0)(key, value)
    }
}

/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn weighter<K: Hash + Eq, V>(
    weight: impl Fn(&K, &V) -> u64 + Send + Sync + 'static,
) -> ClosureWeighter<K, V> {
    ByClosure(Arc::new(weight))
}

/// The crate says nothing about a runtime, so this is the smallest one: the thread sleeps until something wakes it.
#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}
