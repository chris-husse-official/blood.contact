//! What is pasted into a crate that has a function for any type with `Serialize` or `Deserialize`, or a container with one of
//! these as a bound.

/// Blood's own types for serde: a description of the type, and what walks it in both directions. `serde_bridge.rs` has the
/// same list.
pub const BRIDGE: &str = concat!(
    include_str!("bridge/head.rs"),
    include_str!("bridge/description.rs"),
    include_str!("bridge/value.rs"),
    include_str!("bridge/data.rs"),
    include_str!("bridge/writer.rs"),
    include_str!("bridge/reader.rs"),
    include_str!("bridge/records.rs"),
    include_str!("bridge/enums.rs"),
    include_str!("bridge/content.rs"),
);

/// `Serialize` and `Deserialize` for a value that Rust keeps.
pub const ANY: &str = include_str!("any.rs");

