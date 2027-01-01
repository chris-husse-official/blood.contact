//! Why a call has stopped.

use std::fmt;

#[cfg_attr(blood, blood::expose(data))]
pub use upstream::Trap;

#[cfg_attr(blood, blood::expose(as = Failure))]
pub use upstream::Error;
#[cfg_attr(blood, blood::expose(as = Failure))]
pub use upstream::MemoryAccessError;

/// What a host function stops WebAssembly with, and what the caller finds as the reason.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub enum Reason {
    Trap(Trap),
    /// The program has ended itself, as `proc_exit` of WASI does.
    Exit(i32),
    /// A host function has failed.
    Host(String),
    /// An error of wasmtime's: a module that is not valid, an import that is missing.
    Other,
}

/// `wasmtime::Error`, with what can be got from it by `downcast_ref`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Failure {
    pub reason: Reason,
    /// The error and its causes, as `{:#}` writes them.
    pub message: String,
    /// The functions that were running, the innermost one first.
    pub frames: Vec<Frame>,
}

/// `FrameInfo`
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Frame {
    pub index: u32,
    pub name: Option<String>,
    pub module_offset: Option<u64>,
}

/// A [`Reason`] on its way through WebAssembly.
#[derive(Debug)]
struct Stopped(Reason);

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Reason::Trap(trap) => trap.fmt(f),
            Reason::Exit(code) => write!(f, "exit with {code}"),
            Reason::Host(text) => f.write_str(text),
            Reason::Other => f.write_str("a host function has failed"),
        }
    }
}

impl std::error::Error for Stopped {}

impl From<Reason> for upstream::Error {
    fn from(reason: Reason) -> Self {
        match reason {
            Reason::Trap(trap) => trap.into(),
            other => upstream::Error::new(Stopped(other)),
        }
    }
}

impl From<&upstream::Error> for Failure {
    fn from(error: &upstream::Error) -> Self {
        let reason = match (error.downcast_ref::<Stopped>(), error.downcast_ref::<Trap>()) {
            (Some(stopped), _) => stopped.0.clone(),
            (None, Some(trap)) => Reason::Trap(*trap),
            (None, None) => Reason::Other,
        };
        let frames = error.downcast_ref::<upstream::WasmBacktrace>().map_or(&[][..], |trace| trace.frames());
        let frames = frames.iter().map(|frame| Frame {
            index: frame.func_index(),
            name: frame.func_name().map(str::to_owned),
            module_offset: frame.module_offset().map(|at| at as u64),
        });
        Failure { reason, frames: frames.collect(), message: format!("{error:#}") }
    }
}

impl From<upstream::Error> for Failure {
    fn from(error: upstream::Error) -> Self {
        (&error).into()
    }
}

impl From<&upstream::MemoryAccessError> for Failure {
    fn from(error: &upstream::MemoryAccessError) -> Self {
        Failure { reason: Reason::Other, frames: Vec::new(), message: error.to_string() }
    }
}
