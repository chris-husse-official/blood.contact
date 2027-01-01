//! Closures that Rust has for the time of a call.
//!
//! The Rust closure that the wrapper makes borrows from the wrapper's own frame, so rustc itself makes sure that no function
//! can keep it, and it is neither `Send` nor `Sync`.

pub mod make;
pub(super) mod runtime;
pub mod take;
