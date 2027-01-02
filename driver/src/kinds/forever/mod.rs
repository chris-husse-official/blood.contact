//! `&'static str` and `&'static [u8]` as a parameter: what Rust may keep for as long as the program runs.
//!
//! Nothing that Blood has lives that long for certain, so Rust gets a copy that nobody frees: that is what makes the lifetime
//! true, whatever becomes of the argument. There is one copy for each text, however often it comes. To Blood the parameter is
//! a text or a slice like any other, which nothing borrows from after the call.

pub mod make;
pub mod runtime;
pub mod take;
