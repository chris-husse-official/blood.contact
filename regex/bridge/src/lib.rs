//! `regex` for Blood: its types for `str` by their own names, and those for bytes, which have the same names in `regex::bytes`,
//! with `Bytes` before them.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

mod suite;

use std::borrow::Cow;

pub use std::iter::{ExactSizeIterator, IntoIterator};
pub use std::ops::Index;

pub use suite::{Case, Found, run_suite};

#[cfg_attr(blood, blood::expose)]
pub use upstream::escape;

/// What a `Regex` does with more than one type.
///
/// A replacement is anything that is a `Replacer`: a text in which `$1` and `$name` stand for groups, a text as it is, or a closure.
pub trait ByHand {
    type Haystack: ?Sized + ToOwned;
    type Captures<'h>;

    /// `replace`, with a text in which `$` stands for itself.
    ///
    /// By hand: borrowed-data.
    fn replace_no_expand<'h>(
        &self,
        haystack: &'h Self::Haystack,
        replacement: &Self::Haystack,
    ) -> Cow<'h, Self::Haystack>;
    /// `replace`, with a closure.
    ///
    /// By hand: closure-by-trait.
    fn replace_by<'h>(
        &self,
        haystack: &'h Self::Haystack,
        replacement: impl FnMut(&Self::Captures<'_>) -> <Self::Haystack as ToOwned>::Owned,
    ) -> Cow<'h, Self::Haystack>;
    /// `replace_all`, with a closure.
    ///
    /// By hand: closure-by-trait.
    fn replace_all_by<'h>(
        &self,
        haystack: &'h Self::Haystack,
        replacement: impl FnMut(&Self::Captures<'_>) -> <Self::Haystack as ToOwned>::Owned,
    ) -> Cow<'h, Self::Haystack>;
}

/// What `{:?}` writes.
pub trait DebugText: std::fmt::Debug {
    /// By hand: debug-text.
    fn to_debug(&self) -> String {
        format!("{self:?}")
    }
}
impl DebugText for upstream::Regex {}

/// Where a match is.
pub trait Place {
    /// `range`, as its start and its end.
    ///
    /// By hand: range-results.
    fn range_pair(&self) -> (usize, usize);
}

/// What a set of patterns was made of.
pub trait Patterns {
    /// `patterns`, as a copy.
    ///
    /// By hand: lists-of-texts.
    fn patterns_copied(&self) -> Vec<String>;
}

macro_rules! by_hand {
    ($module:path, $haystack:ty) => {
        const _: () = {
            use $module as upstream;
            impl ByHand for upstream::Regex {
                type Haystack = $haystack;
                type Captures<'h> = upstream::Captures<'h>;

                fn replace_no_expand<'h>(
                    &self,
                    haystack: &'h $haystack,
                    replacement: &$haystack,
                ) -> Cow<'h, $haystack> {
                    self.replace(haystack, upstream::NoExpand(replacement))
                }
                fn replace_by<'h>(
                    &self,
                    haystack: &'h $haystack,
                    replacement: impl FnMut(&upstream::Captures<'_>) -> <$haystack as ToOwned>::Owned,
                ) -> Cow<'h, $haystack> {
                    self.replace(haystack, replacement)
                }
                fn replace_all_by<'h>(
                    &self,
                    haystack: &'h $haystack,
                    replacement: impl FnMut(&upstream::Captures<'_>) -> <$haystack as ToOwned>::Owned,
                ) -> Cow<'h, $haystack> {
                    self.replace_all(haystack, replacement)
                }
            }

            impl Place for upstream::Match<'_> {
                fn range_pair(&self) -> (usize, usize) {
                    let range = self.range();
                    (range.start, range.end)
                }
            }

            impl Patterns for upstream::RegexSet {
                fn patterns_copied(&self) -> Vec<String> {
                    self.patterns().to_vec()
                }
            }
        };
    };
}
by_hand!(::upstream, str);

#[cfg_attr(blood, blood::expose)]
pub use upstream::CaptureLocations;
#[cfg_attr(blood, blood::expose)]
pub use upstream::CaptureMatches;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::CaptureNames;
#[cfg_attr(blood, blood::expose(traits = [Index], with = [extract(N = 1), extract(N = 2), extract(N = 3)]))]
pub use upstream::Captures;
#[cfg_attr(blood, blood::expose(traits = [Place]))]
pub use upstream::Match;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Matches;
#[cfg_attr(blood, blood::expose(traits = [ByHand, DebugText]))]
pub use upstream::Regex;
#[cfg_attr(blood, blood::expose)]
pub use upstream::RegexBuilder;
#[cfg_attr(blood, blood::expose(traits = [Patterns], with = [new(S = String)]))]
pub use upstream::RegexSet;
#[cfg_attr(blood, blood::expose(with = [new(S = String)]))]
pub use upstream::RegexSetBuilder;
#[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
pub use upstream::SetMatches;
#[cfg_attr(blood, blood::expose)]
pub use upstream::SetMatchesIntoIter;
#[cfg_attr(blood, blood::expose)]
pub use upstream::SetMatchesIter;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Split;
#[cfg_attr(blood, blood::expose)]
pub use upstream::SplitN;
#[cfg_attr(blood, blood::expose)]
pub use upstream::SubCaptureMatches;

mod of_bytes {
    use super::*;
    use ::upstream as crate_;
    use crate_::bytes;

    mod upstream_bytes {
        pub use ::upstream::bytes::*;
    }
    by_hand!(upstream_bytes, [u8]);

    #[cfg_attr(blood, blood::expose(traits = [ByHand], with = [replace(R = &[u8]), replace_all(R = &[u8]), replacen(R = &[u8])]))]
    pub type BytesRegex = bytes::Regex;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesRegexBuilder = bytes::RegexBuilder;
    #[cfg_attr(blood, blood::expose(traits = [Place]))]
    pub type BytesMatch<'h> = bytes::Match<'h>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesMatches<'r, 'h> = bytes::Matches<'r, 'h>;
    #[cfg_attr(blood, blood::expose(traits = [Index], with = [extract(N = 1), extract(N = 2), extract(N = 3)]))]
    pub type BytesCaptures<'h> = bytes::Captures<'h>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesCaptureMatches<'r, 'h> = bytes::CaptureMatches<'r, 'h>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesCaptureLocations = bytes::CaptureLocations;
    #[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
    pub type BytesCaptureNames<'r> = bytes::CaptureNames<'r>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSubCaptureMatches<'c, 'h> = bytes::SubCaptureMatches<'c, 'h>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSplit<'r, 'h> = bytes::Split<'r, 'h>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSplitN<'r, 'h> = bytes::SplitN<'r, 'h>;
    #[cfg_attr(blood, blood::expose(traits = [Patterns], with = [new(S = String)]))]
    pub type BytesRegexSet = bytes::RegexSet;
    #[cfg_attr(blood, blood::expose(with = [new(S = String)]))]
    pub type BytesRegexSetBuilder = bytes::RegexSetBuilder;
    #[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
    pub type BytesSetMatches = bytes::SetMatches;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSetMatchesIntoIter = bytes::SetMatchesIntoIter;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSetMatchesIter<'a> = bytes::SetMatchesIter<'a>;
}
pub use of_bytes::*;
