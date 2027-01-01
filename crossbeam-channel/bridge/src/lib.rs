//! `crossbeam-channel` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! The line `By hand:` names the entry in `gaps.toml` that says why `blood::expose` does not do it.

mod select;

pub use select::{Select, SelectedOperation};
pub use std::iter::IntoIterator;
use std::time::Duration;
use upstream::{SendTimeoutError, TrySendError};

#[cfg_attr(blood, blood::expose)]
pub type Sender<T> = upstream::Sender<T>;
#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type Receiver<T> = upstream::Receiver<T>;
#[cfg_attr(blood, blood::expose)]
pub type Iter<'a, T> = upstream::Iter<'a, T>;
#[cfg_attr(blood, blood::expose)]
pub type TryIter<'a, T> = upstream::TryIter<'a, T>;
#[cfg_attr(blood, blood::expose)]
pub type IntoIter<T> = upstream::IntoIter<T>;
/// What `after`, `at` and `tick` give, whose messages are times.
#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub type Clock = upstream::Receiver<Instant>;
#[cfg_attr(blood, blood::expose)]
pub type ClockIter<'a> = upstream::Iter<'a, Instant>;
#[cfg_attr(blood, blood::expose)]
pub type ClockTryIter<'a> = upstream::TryIter<'a, Instant>;
#[cfg_attr(blood, blood::expose)]
pub type ClockIntoIter = upstream::IntoIter<Instant>;
#[cfg_attr(blood, blood::expose)]
pub use std::time::Instant;

#[cfg_attr(blood, blood::expose)]
pub use upstream::RecvError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::RecvTimeoutError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::TryRecvError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::ReadyTimeoutError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::SelectTimeoutError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::TryReadyError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::TrySelectError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::after;
#[cfg_attr(blood, blood::expose)]
pub use upstream::at;
#[cfg_attr(blood, blood::expose)]
pub use upstream::bounded;
#[cfg_attr(blood, blood::expose)]
pub use upstream::never;
#[cfg_attr(blood, blood::expose)]
pub use upstream::tick;
#[cfg_attr(blood, blood::expose)]
pub use upstream::unbounded;

/// `never` with times for messages.
///
/// By hand: types-of-rust.
#[cfg_attr(blood, blood::visible)]
pub fn never_clock() -> Clock {
    upstream::never()
}

/// Why a message did not go.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq)]
pub enum NotSent {
    Full,
    Timeout,
    Disconnected,
}

/// The message comes back.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn send_back<T>(to: &Sender<T>, message: T) -> Option<T> {
    to.send(message).err().map(|error| error.0)
}

/// The message comes back.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn try_send_back<T>(to: &Sender<T>, message: T) -> Option<(NotSent, T)> {
    to.try_send(message).err().map(|error| match error {
        TrySendError::Full(message) => (NotSent::Full, message),
        TrySendError::Disconnected(message) => (NotSent::Disconnected, message),
    })
}

/// The message comes back.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn send_timeout_back<T>(to: &Sender<T>, message: T, timeout: Duration) -> Option<(NotSent, T)> {
    to.send_timeout(message, timeout).err().map(back)
}

/// The message comes back.
///
/// By hand: value-in-error.
#[cfg_attr(blood, blood::visible)]
pub fn send_deadline_back<T>(to: &Sender<T>, message: T, deadline: Instant) -> Option<(NotSent, T)> {
    to.send_deadline(message, deadline).err().map(back)
}

fn back<T>(error: SendTimeoutError<T>) -> (NotSent, T) {
    match error {
        SendTimeoutError::Timeout(message) => (NotSent::Timeout, message),
        SendTimeoutError::Disconnected(message) => (NotSent::Disconnected, message),
    }
}
