//! `ropey` for Blood: the types and the functions of the crate by their own names.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

mod texts;

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

pub use std::cmp::PartialEq;
pub use std::convert::From;
pub use std::iter::{ExactSizeIterator, FromIterator};

pub use texts::{LONG_GRAPHEMES, MAX_BYTES, MEDIUM, NON_ASCII, SMALL_ASCII, TEST_TEXT};

/// What a `Rope` and a `RopeSlice` have besides their methods.
pub trait ByHand {
    /// Whether the `Cow` of it borrows, which Blood does not see in a text.
    ///
    /// By hand: borrowed-or-owned.
    fn cow_borrows(&self) -> bool;
    /// `Hash::hash`, with a new hasher of the tests of the crate, and what that gives in the end.
    ///
    /// By hand: other-instances.
    fn hash_test(&self) -> u64;
}

/// What only a `Rope` has.
pub trait Whole: Sized {
    /// `write_to`, into a list.
    ///
    /// By hand: other-instances.
    fn write_to_list(&self) -> Vec<u8>;
    /// `Hash::hash_slice` for a list of two ropes, which are `self` and `other`, and what the hasher of a `HashMap` gives.
    ///
    /// By hand: other-instances.
    fn hash_slice_with(&self, other: &Self) -> u64;
}

macro_rules! by_hand {
    ($type:ty) => {
        impl ByHand for $type {
            fn cow_borrows(&self) -> bool {
                matches!(cow(self), Cow::Borrowed(_))
            }
            fn hash_test(&self) -> u64 {
                let mut hasher = texts::TestHasher::default();
                self.hash(&mut hasher);
                hasher.finish()
            }
        }
    };
}
by_hand!(upstream::Rope);
by_hand!(upstream::RopeSlice<'_>);

/// The conversion of either type: a `RopeSlice` is converted by value, and a `Rope` by reference.
trait ToCow {
    fn to_cow(&self) -> Cow<'_, str>;
}
impl ToCow for upstream::Rope {
    fn to_cow(&self) -> Cow<'_, str> {
        self.into()
    }
}
impl ToCow for upstream::RopeSlice<'_> {
    fn to_cow(&self) -> Cow<'_, str> {
        (*self).into()
    }
}
fn cow(from: &impl ToCow) -> Cow<'_, str> {
    from.to_cow()
}

impl Whole for upstream::Rope {
    fn write_to_list(&self) -> Vec<u8> {
        let mut list = Vec::new();
        self.write_to(&mut list).expect("a list takes everything");
        list
    }
    fn hash_slice_with(&self, other: &Self) -> u64 {
        let mut hasher = DefaultHasher::new();
        Self::hash_slice(&[self.clone(), other.clone()], &mut hasher);
        hasher.finish()
    }
}

#[cfg_attr(blood, blood::expose(methods = [.., assert_integrity, assert_invariants], traits = [ByHand, Whole, From, FromIterator, PartialEq], with = [from_reader(reader = &[u8])]))]
pub use upstream::Rope;
#[cfg_attr(blood, blood::expose(methods = [.., _append_chunk, _finish_no_fix]))]
pub use upstream::RopeBuilder;
#[cfg_attr(blood, blood::expose(traits = [ByHand, From, PartialEq]))]
pub use upstream::RopeSlice;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::iter::Bytes;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::iter::Chars;
#[cfg_attr(blood, blood::expose)]
pub use upstream::iter::Chunks;
#[cfg_attr(blood, blood::expose(methods = [.., from_str_pt], traits = [ExactSizeIterator]))]
pub use upstream::iter::Lines;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::byte_to_char_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::byte_to_line_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::char_to_byte_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::char_to_line_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::line_to_byte_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::line_to_char_idx;
