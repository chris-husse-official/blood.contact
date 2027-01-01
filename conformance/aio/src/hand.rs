//! What tokio has in a form that Blood cannot use, each with the reason.

use crate::error::Error;
use std::io::ErrorKind;
use tokio::fs::DirEntry;
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout};

/// A public field of a type whose other fields are private.
#[cfg_attr(blood, blood::visible)]
pub fn take_stdin(child: &mut Child) -> Option<ChildStdin> {
    child.stdin.take()
}

#[cfg_attr(blood, blood::visible)]
pub fn take_stdout(child: &mut Child) -> Option<ChildStdout> {
    child.stdout.take()
}

#[cfg_attr(blood, blood::visible)]
pub fn take_stderr(child: &mut Child) -> Option<ChildStderr> {
    child.stderr.take()
}

/// An `OsString`, which need not be UTF-8.
#[cfg_attr(blood, blood::visible)]
pub fn entry_name(entry: &DirEntry) -> Result<String, Error> {
    let not_text = |name| Error::new(ErrorKind::InvalidData, format!("{name:?} is not UTF-8"));
    entry.file_name().into_string().map_err(not_text)
}

/// Texts that are borrowed for as long as the operation takes.
#[cfg_attr(blood, blood::visible)]
pub async fn join_later(texts: &[&str], between: &str) -> String {
    tokio::task::yield_now().await;
    texts.join(between)
}
