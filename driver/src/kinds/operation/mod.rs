//! Functions that return a future. A call waits for it, or starts it and waits later.
//!
//! What starts one, and waits for it later:
//!
//! ```text
//! __blood_<crate>__0start_<Owner>__<name>(<arguments>) -> Reply            // `word` is the operation
//! __blood_<crate>__0wait_<Owner>__<name>(out, <slots>, operation) -> Reply // ends the operation; as the call itself
//! __blood_<crate>__0wait_for(operation, nanoseconds) -> Reply              // `word`: whether it has finished
//! __blood_<crate>__0cancel(operation) -> Reply                             // ends the operation
//! ```
//!
//! An operation belongs to one caller, who ends it once, and uses it from one thread at a time. The objects it was
//! started with as `&T` have to stay until it has ended, and nobody may even read an object or a slice that it was started
//! with as `&mut`. Nothing else is borrowed: a text or a `&` slice is copied.
//!
//! The operation and its future live in one block. A small task that the runtime runs, and that owns a half of the
//! block, polls the future there. So the caller can drop the future itself, at any time, and be sure that nothing
//! uses what it borrows any more. That the task goes on a little longer in the runtime does no harm.
//!
//! A future that is not `Send` stays on the thread that has started it: see [`local`].
//!
//! How an operation ends, whatever the crate's runtime does:
//!
//! - The future is ready: its value waits for `wait`.
//! - It panics, or its drop does: `wait` gives status 2, and the runtime does not notice.
//! - The runtime drops the task, as it does when it shuts down: `wait` panics, which is status 2.
//! - `cancel`: the future is dropped at its last `.await`, in the caller's thread, with the runtime at hand. If it is
//!   being polled, `cancel` waits until it gets to the next `.await`.

mod closures;
mod local;
pub mod make;
pub mod marked;
pub mod names;
mod parameters;
mod runtime;
pub mod shared;
pub mod take;
pub mod view;
