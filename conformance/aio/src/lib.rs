//! tokio's own types and functions for Blood: nearly every line here is a `pub use`.
//!
//! What is written by hand, and why, stands in `hand.rs`.

pub mod error;
pub mod fs;
pub mod hand;
pub mod native;
pub mod net;
pub mod process;
pub mod sync;
pub mod time;

use std::cell::Cell;
use std::future::Future;
use std::sync::LazyLock;
use tokio::runtime::{Handle, Runtime};

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("a runtime"));

/// Many functions of tokio's that are not `async` use the runtime of their thread, and panic without one.
#[cfg_attr(blood, blood::enter)]
pub fn enter() {
    thread_local! { static IS_READY: Cell<bool> = const { Cell::new(false) } }
    #[cold]
    fn enter_for_good(is_ready: &Cell<bool>) {
        // The threads of a runtime have it already, and count what enters and leaves.
        if Handle::try_current().is_err() {
            is_ready.set(true);
            std::mem::forget(RUNTIME.enter());
        }
    }
    IS_READY.with(|is_ready| if !is_ready.get() { enter_for_good(is_ready) });
}

/// A closure of Blood's that a thread of the runtime calls may wait, too: another thread does the runtime's work then.
#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    tokio::task::block_in_place(|| RUNTIME.block_on(future))
}

#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    RUNTIME.spawn(future);
}
