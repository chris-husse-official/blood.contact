//! Other programs, and the signals that this one gets.

pub use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tokio::io::{BufReader, Lines};

/// How a program has ended: what Blood gets instead of an `ExitStatus`.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit {
    /// What it returned, unless a signal ended it.
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

#[cfg_attr(blood, blood::expose(as = Exit))]
pub use std::process::ExitStatus;

impl From<&ExitStatus> for Exit {
    fn from(status: &ExitStatus) -> Exit {
        Exit { code: status.code(), signal: std::os::unix::process::ExitStatusExt::signal(status) }
    }
}

impl From<Exit> for ExitStatus {
    fn from(exit: Exit) -> ExitStatus {
        let word = exit.code.map_or(exit.signal.unwrap_or(0), |code| (code & 0xff) << 8);
        std::os::unix::process::ExitStatusExt::from_raw(word)
    }
}

#[cfg_attr(blood, blood::expose(data))]
pub use std::process::Output;
#[cfg_attr(blood, blood::expose)]
pub use std::process::Stdio;
#[cfg_attr(blood, blood::expose)]
pub use tokio::process::Child;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt]))]
pub use tokio::process::ChildStderr;
#[cfg_attr(blood, blood::expose(traits = [AsyncWriteExt]))]
pub use tokio::process::ChildStdin;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt]))]
pub use tokio::process::ChildStdout;
#[cfg_attr(blood, blood::expose)]
pub use tokio::process::Command;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt, AsyncBufReadExt]))]
pub type ChildReader = BufReader<ChildStdout>;
#[cfg_attr(blood, blood::expose)]
pub type ChildLines = Lines<BufReader<ChildStdout>>;

#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::ctrl_c;
#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::unix::Signal;
#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::unix::SignalKind;
#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::unix::signal;
