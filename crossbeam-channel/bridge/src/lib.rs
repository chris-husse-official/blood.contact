//! `crossbeam-channel` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! The line `By hand:` names the entry in `gaps.toml` that says why `blood::expose` does not do it.

mod select;

pub use select::{Select, SelectedOperation};
pub use std::iter::IntoIterator;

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

/// Each of these has the message that did not go.
#[cfg_attr(blood, blood::expose)]
pub type SendError<T> = upstream::SendError<T>;
#[cfg_attr(blood, blood::expose)]
pub type TrySendError<T> = upstream::TrySendError<T>;
#[cfg_attr(blood, blood::expose)]
pub type SendTimeoutError<T> = upstream::SendTimeoutError<T>;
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
#[cfg_attr(blood, blood::expose(with = [never(T = _), never(T = Instant)]))]
pub use upstream::never;
#[cfg_attr(blood, blood::expose)]
pub use upstream::tick;
#[cfg_attr(blood, blood::expose)]
pub use upstream::unbounded;
