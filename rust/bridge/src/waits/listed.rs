//! Traits of another crate that wait, listed in the mark of a type.

pub use plainlib::{Fetch, Sink, SinkExt};

#[cfg_attr(blood, blood::expose(traits = [Fetch]))]
pub use plainlib::Shop;

/// Takes texts only, one step after the other.
#[cfg_attr(blood, blood::expose(traits = [Sink]))]
pub type TextPipe = plainlib::Pipe<String>;

#[cfg_attr(blood, blood::expose(traits = [SinkExt]))]
pub type AnyPipe<T> = plainlib::Pipe<T>;
