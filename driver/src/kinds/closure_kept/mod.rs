//! Closures that Rust may keep.
//!
//! If the parameter asks for a lifetime, for `Send` or for `Sync`, or is a `Box<dyn Fn()>`, Rust may keep the closure and
//! call it from anywhere, when Blood's frame is long gone. So Blood gives nothing of its frame: the C function captures
//! nothing, and next to it comes a value of Blood's, the state, and the function to run with it (see `Kept` in
//! `runtime.rs`). Each call passes the address of the state in front of the context. Blood takes the state out of there for
//! a `FnOnce`, changes it in place for a `FnMut`, and only reads it for a `Fn`.
//!
//! ```text
//! <name>: extern "C" fn(<arguments>, [answer: u64], state: u64, context) -> Reply, <name>_context: *mut c_void,
//! <name>_end: extern "C" fn(state: u64, context), <name>_end_context: *mut c_void, <name>_state: *const u64
//! ```

pub mod make;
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
    pub clone: bool,
}
