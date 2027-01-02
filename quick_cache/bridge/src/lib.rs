//! `quick_cache` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! The line `By hand:` names the entry in `gaps.toml` that says why `blood::expose` does not do it.

pub mod sync;
pub mod unsync;

use std::pin::pin;
use std::sync::Arc;
#[cfg(not(target_family = "wasm"))]
use std::sync::LazyLock;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
#[cfg(not(target_family = "wasm"))]
use tokio::runtime::Runtime;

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
/// A type of Blood says what an entry weighs: `impl quick_cache.Weighter<u64, str> for Lengths`.
#[cfg_attr(blood, blood::expose)]
pub use upstream::Weighter;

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

/// Lets a future run that Blood has started, and waits for later.
#[cfg(not(target_family = "wasm"))]
#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("a runtime"));
    RUNTIME.spawn(future);
}
