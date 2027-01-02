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

pub use basic::SavedSlotMap;
pub use dense::SavedDenseSlotMap;
pub use hop::SavedHopSlotMap;
pub use keys::{MessageKey, MyKey, PlayerKey, PositionKey, RocketKey, SavedKey, UserKey};
pub use secondary::SavedSecondaryMap;
pub use sparse_secondary::SavedSparseSecondaryMap;
#[cfg_attr(blood, blood::expose(traits = [Key]))]
pub use upstream::DefaultKey;
#[cfg_attr(blood, blood::expose)]
pub use upstream::KeyData;

#[cfg_attr(blood, blood::expose)]
pub use std::hash::RandomState;

// The format of the crate's tests, for each type that they write and read.
#[cfg_attr(blood, blood::expose(with = [
    to_string(T = DefaultKey),
    to_string(T = SavedSlotMap),
    to_string(T = SavedDenseSlotMap),
    to_string(T = SavedHopSlotMap),
    to_string(T = SavedSecondaryMap),
    to_string(T = SavedSparseSecondaryMap),
]))]
pub use serde_json::to_string;
#[cfg_attr(blood, blood::expose(with = [
    from_str(T = DefaultKey),
    from_str(T = KeyData),
    from_str(T = SavedSlotMap),
    from_str(T = SavedDenseSlotMap),
    from_str(T = SavedHopSlotMap),
    from_str(T = SavedSecondaryMap),
    from_str(T = SavedSparseSecondaryMap),
]))]
pub use serde_json::from_str;
