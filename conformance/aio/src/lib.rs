//! tokio's own types and functions for Blood: nearly every line here is a `pub use`.
//!
//! What is written by hand, and why, stands in `hand.rs`.

pub mod error;
pub mod fs;
pub mod hand;
pub mod net;
pub mod process;
pub mod sync;
pub mod time;

use std::future::Future;
use std::sync::LazyLock;
use tokio::runtime::Runtime;

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("a runtime"));

#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    RUNTIME.block_on(future)
}

#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    RUNTIME.spawn(future);
}
