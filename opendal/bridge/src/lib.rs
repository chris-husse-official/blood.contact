//! Apache OpenDAL for Blood: one API for files wherever they are. Here with the services `memory` and `fs`.

use std::cell::Cell;
use std::future::Future;
use std::sync::LazyLock;
use std::time::Duration;
use tokio::runtime::{Handle, Runtime};
use upstream::layers::{RetryLayer, TimeoutLayer};

pub mod data;
pub mod native;

pub use data::*;

pub use tokio_stream::StreamExt;

#[cfg_attr(blood, blood::expose)]
pub use upstream::Operator;
#[cfg_attr(blood, blood::expose)]
pub use upstream::OperatorInfo;
#[cfg_attr(blood, blood::expose)]
pub use upstream::OperatorUri;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Capability;
#[cfg_attr(blood, blood::expose)]
pub use upstream::EntryMode;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Buffer;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Reader;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Writer;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Copier;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Deleter;
#[cfg_attr(blood, blood::expose(traits = [StreamExt]))]
pub use upstream::Lister;
#[cfg_attr(blood, blood::expose(traits = [StreamExt]))]
pub use upstream::BufferStream;
#[cfg_attr(blood, blood::expose)]
pub use upstream::BytesRange;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::CopyOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::DeleteOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::DeleterOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::ListOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::ReadOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::ReaderOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::RenameOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::StatOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::WriteOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::options::RestoreOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Hints;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::ErrorKind;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::Checksum;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::ChecksumAlgo;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::WriteChecksum;

/// The crate's own way to make its services known runs before `main`, and a linker takes no such code out of a static
/// library: the gap code-before-main.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    upstream::install_default();
    Runtime::new().expect("a runtime")
});

/// Some functions that are not `async` start work on the runtime of their thread.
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

#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    tokio::task::block_in_place(|| RUNTIME.block_on(future))
}

#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    RUNTIME.spawn(future);
}

/// `op.layer(RetryLayer::new()..)`: what fails for the moment is tried again, `times` at most.
///
/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn with_retry(op: Operator, times: usize, first_delay: Duration) -> Operator {
    op.layer(RetryLayer::new().with_max_times(times).with_min_delay(first_delay))
}

/// `op.layer(TimeoutLayer::new()..)`: no operation takes longer.
///
/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn with_timeout(op: Operator, limit: Duration) -> Operator {
    op.layer(TimeoutLayer::new().with_timeout(limit).with_io_timeout(limit))
}

/// `op.delete_iter(paths)`.
///
/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub async fn delete_all(op: &Operator, paths: Vec<String>) -> Result<(), Error> {
    op.delete_iter(paths).await
}

/// `Buffer::from(bytes)`, which also takes a text of Blood's.
///
/// By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn buffer(bytes: Vec<u8>) -> Buffer {
    bytes.into()
}

/// `buffer.slice(from..to)`.
///
/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn slice(buffer: &Buffer, from: usize, to: usize) -> Buffer {
    buffer.slice(from..to)
}
