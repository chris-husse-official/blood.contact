//! `indexmap` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! Every function here is written by hand, and calls one function of the crate. The line `By hand:` names
//! the entry in `gaps.toml` that says why `blood::expose` does not do it.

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
