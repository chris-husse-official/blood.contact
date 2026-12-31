//! Safe Rust that does what few crates do, and that every bridge has to stand.
#![forbid(unsafe_code)]

mod ends;
mod lenient;

pub use ends::*;
pub use lenient::*;
