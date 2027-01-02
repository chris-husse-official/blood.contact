//! Closures that Rust may keep.
//!
//! If the parameter asks for a lifetime, for `Send` or for `Sync`, or is a `Box<dyn Fn()>`, Rust may keep the closure and
//! call it from anywhere, when Blood's frame is long gone. So Blood gives nothing of its frame: the C function captures
//! nothing, and next to it comes a value of Blood's, the state, and the function to run with it (see `Kept` in
//! `runtime.rs`). Each call passes the address of the state in front of the context. Blood takes the state out of there for
//! a `FnOnce`, changes it in place for a `FnMut`, and only reads it for a `Fn`.
//!
//! All copies that Rust makes of one have the same state. Those of a `FnMut` take turns. One that Rust has for ever (`Copy`,
//! `&'static`) is never dropped, and neither is its state.
//!
//! ```text
//! <name>: extern "C" fn(<arguments>, [answer: u64], state: u64, context) -> Reply, <name>_context: *mut c_void,
//! <name>_end: extern "C" fn(state: u64, context), <name>_end_context: *mut c_void, <name>_state: *const u64
//! ```

pub mod make;
pub mod pointed;
pub(super) mod runtime;
pub mod take;

/// What Rust may do with a closure that can outlive the call or leave the thread. Blood gives such a one as a value, its
/// state, and a function that captures nothing.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Kept {
    /// Call it on another thread, or drop it there.
    pub send: bool,
    /// Call it on several at once.
    pub sync: bool,
    /// Make more of it, which all have the same state.
    pub copies: Copies,
    /// Use it as a function pointer, which has no room for a state: see [`pointed`].
    pub pointer: bool,
}

/// How Rust makes more of a closure.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Copies {
    #[default]
    None,
    Cloned,
    /// By itself, so that nobody knows when the last one is gone. Its state stays for ever.
    Copied,
}
