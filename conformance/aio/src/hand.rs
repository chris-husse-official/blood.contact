//! What tokio has in a form that Blood cannot use, each with the reason.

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

/// Texts that are borrowed for as long as the operation takes.
#[cfg_attr(blood, blood::visible)]
pub async fn join_later(texts: &[&str], between: &str) -> String {
    tokio::task::yield_now().await;
    texts.join(between)
}
