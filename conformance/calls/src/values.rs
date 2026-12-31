//! A container that asks its values in the middle of a change.

/// In order. An insertion compares, and one into a full node moves half of it to a new one.
#[cfg_attr(blood, blood::expose)]
pub type Ranked<T: Ord> = std::collections::BTreeSet<T>;
