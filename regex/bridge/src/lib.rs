//! `regex` for Blood: its types for `str` by their own names, and those for bytes, which have the same names in `regex::bytes`,
//! with `Bytes` before them.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

mod suite;

use std::borrow::Cow;

pub use std::iter::{ExactSizeIterator, IntoIterator};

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
    /// By hand: trait-parameters.
    fn replace_no_expand<'h>(
        &self,
        haystack: &'h Self::Haystack,
        replacement: &Self::Haystack,
    ) -> Cow<'h, Self::Haystack>;
    /// `replace`, with a closure.
    ///
    /// By hand: trait-parameters.
    fn replace_by<'h>(
        &self,
        haystack: &'h Self::Haystack,
        replacement: impl FnMut(&Self::Captures<'_>) -> <Self::Haystack as ToOwned>::Owned,
    ) -> Cow<'h, Self::Haystack>;
    /// `replace_all`, with a closure.
    ///
    /// By hand: trait-parameters.
    fn replace_all_by<'h>(
        &self,
        haystack: &'h Self::Haystack,
        replacement: impl FnMut(&Self::Captures<'_>) -> <Self::Haystack as ToOwned>::Owned,
    ) -> Cow<'h, Self::Haystack>;
}

/// A replacement that is a text in which `$1` and `$name` stand for groups. `Regex` takes one by itself.
pub trait ReplaceByText {
    /// `replace`, with a text.
    ///
    /// By hand: trait-parameters.
    fn replace_by_text<'h>(&self, haystack: &'h [u8], replacement: &[u8]) -> Cow<'h, [u8]>;
    /// `replace_all`, with a text.
    ///
    /// By hand: trait-parameters.
    fn replace_all_by_text<'h>(&self, haystack: &'h [u8], replacement: &[u8]) -> Cow<'h, [u8]>;
    /// `replacen`, with a text.
    ///
    /// By hand: trait-parameters.
    fn replacen_by_text<'h>(&self, haystack: &'h [u8], limit: usize, replacement: &[u8]) -> Cow<'h, [u8]>;
}

/// What the groups of a match have besides their methods.
pub trait Groups {
    type Haystack: ?Sized;
    /// It borrows from what was searched.
    type Text;

    /// `&captures[index]`.
    ///
    /// By hand: operators.
    fn at(&self, index: usize) -> &Self::Haystack;
    /// `&captures[name]`.
    ///
    /// By hand: operators.
    fn named(&self, name: &str) -> &Self::Haystack;
    /// `extract`, for a regex with one group.
    ///
    /// By hand: const-generics.
    fn extract_1(&self) -> (Self::Text, Self::Text);
    /// `extract`, for a regex with two groups.
    ///
    /// By hand: const-generics.
    fn extract_2(&self) -> (Self::Text, Self::Text, Self::Text);
    /// `extract`, for a regex with three groups.
    ///
    /// By hand: const-generics.
    fn extract_3(&self) -> (Self::Text, Self::Text, Self::Text, Self::Text);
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

/// What is made of many patterns.
pub trait FromPatterns: Sized {
    type Made;

    /// `new`.
    ///
    /// By hand: trait-parameters.
    fn new_of(patterns: &[String]) -> Self::Made;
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

            impl<'h> Groups for upstream::Captures<'h> {
                type Haystack = $haystack;
                type Text = &'h $haystack;

                fn at(&self, index: usize) -> &$haystack {
                    &self[index]
                }
                fn named(&self, name: &str) -> &$haystack {
                    &self[name]
                }
                fn extract_1(&self) -> (&'h $haystack, &'h $haystack) {
                    let (all, [a]) = self.extract();
                    (all, a)
                }
                fn extract_2(&self) -> (&'h $haystack, &'h $haystack, &'h $haystack) {
                    let (all, [a, b]) = self.extract();
                    (all, a, b)
                }
                fn extract_3(&self) -> (&'h $haystack, &'h $haystack, &'h $haystack, &'h $haystack) {
                    let (all, [a, b, c]) = self.extract();
                    (all, a, b, c)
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

            impl FromPatterns for upstream::RegexSet {
                type Made = Result<Self, upstream::Error>;
                fn new_of(patterns: &[String]) -> Result<Self, upstream::Error> {
                    Self::new(patterns)
                }
            }

            impl FromPatterns for upstream::RegexSetBuilder {
                type Made = Self;
                fn new_of(patterns: &[String]) -> Self {
                    Self::new(patterns)
                }
            }
        };
    };
}
by_hand!(::upstream, str);

impl ReplaceByText for upstream::bytes::Regex {
    fn replace_by_text<'h>(&self, haystack: &'h [u8], replacement: &[u8]) -> Cow<'h, [u8]> {
        self.replace(haystack, replacement)
    }
    fn replace_all_by_text<'h>(&self, haystack: &'h [u8], replacement: &[u8]) -> Cow<'h, [u8]> {
        self.replace_all(haystack, replacement)
    }
    fn replacen_by_text<'h>(&self, haystack: &'h [u8], limit: usize, replacement: &[u8]) -> Cow<'h, [u8]> {
        self.replacen(haystack, limit, replacement)
    }
}

#[cfg_attr(blood, blood::expose)]
pub use upstream::CaptureLocations;
#[cfg_attr(blood, blood::expose)]
pub use upstream::CaptureMatches;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::CaptureNames;
#[cfg_attr(blood, blood::expose(traits = [Groups]))]
pub use upstream::Captures;
#[cfg_attr(blood, blood::expose(traits = [Place]))]
pub use upstream::Match;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Matches;
#[cfg_attr(blood, blood::expose(traits = [ByHand, DebugText]))]
pub use upstream::Regex;
#[cfg_attr(blood, blood::expose)]
pub use upstream::RegexBuilder;
#[cfg_attr(blood, blood::expose(traits = [FromPatterns, Patterns]))]
pub use upstream::RegexSet;
#[cfg_attr(blood, blood::expose(traits = [FromPatterns]))]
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
        pub use ::upstream::Error;
        pub use ::upstream::bytes::*;
    }
    by_hand!(upstream_bytes, [u8]);

    #[cfg_attr(blood, blood::expose(traits = [ByHand, ReplaceByText]))]
    pub type BytesRegex = bytes::Regex;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesRegexBuilder = bytes::RegexBuilder;
    #[cfg_attr(blood, blood::expose(traits = [Place]))]
    pub type BytesMatch<'h> = bytes::Match<'h>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesMatches<'r, 'h> = bytes::Matches<'r, 'h>;
    #[cfg_attr(blood, blood::expose(traits = [Groups]))]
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
    #[cfg_attr(blood, blood::expose(traits = [FromPatterns, Patterns]))]
    pub type BytesRegexSet = bytes::RegexSet;
    #[cfg_attr(blood, blood::expose(traits = [FromPatterns]))]
    pub type BytesRegexSetBuilder = bytes::RegexSetBuilder;
    #[cfg_attr(blood, blood::expose(traits = [IntoIterator]))]
    pub type BytesSetMatches = bytes::SetMatches;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSetMatchesIntoIter = bytes::SetMatchesIntoIter;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesSetMatchesIter<'a> = bytes::SetMatchesIter<'a>;
}
pub use of_bytes::*;
