//! Exposes a type of a real crate from the registry.

#[cfg_attr(blood, blood::expose(methods = [from_str, insert, len_chars]))]
pub use ropey::Rope;
