//! `slotmap` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! Every function here is written by hand, and calls one function of the crate. The line `By hand:` names
//! the entry in `gaps.toml` that says why `blood::expose` does not do it.

pub mod basic;
pub mod dense;
pub mod hop;
pub mod keys;
pub mod secondary;
pub mod sparse_secondary;

pub use upstream::Key;

pub use keys::{MessageKey, MyKey, PlayerKey, PositionKey, RocketKey, SavedKey, UserKey};
#[cfg_attr(blood, blood::expose(traits = [Key]))]
pub use upstream::DefaultKey;
#[cfg_attr(blood, blood::expose)]
pub use upstream::KeyData;

#[cfg_attr(blood, blood::expose)]
pub use std::hash::RandomState;
// Not exposed: an error that is an object comes as its text.
pub use serde_json::Error as JsonError;
pub fn broken() -> u8 { "no number" }
