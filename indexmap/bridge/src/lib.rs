//! `indexmap` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! Every function here is written by hand, and calls one function of the crate. The line `By hand:` says why
//! `blood::expose` does not do it, with the name of the entry in `gaps.toml`.

pub mod map;
pub mod parallel;
pub mod raw;
pub mod set;

/// Where a range starts or ends, for the functions that take any range.
#[cfg_attr(blood, blood::expose)]
pub type Bound = std::ops::Bound<usize>;

/// Why `get_disjoint_indices_mut` gives nothing.
#[cfg_attr(blood, blood::expose)]
pub use upstream::GetDisjointMutError;

/// Where a value would go that a binary search didn't find: Blood's failures are types, not numbers.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missing {
    pub at: usize,
}
