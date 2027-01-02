//! `regex` for Blood: its types for `str` by their own names, and those for bytes, which have the same names in `regex::bytes`,
//! with `Bytes` before them.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

mod suite;

pub use std::iter::{ExactSizeIterator, IntoIterator};
pub use std::ops::Index;

pub use suite::{Case, Found, run_suite};

#[cfg_attr(blood, blood::expose)]
pub use upstream::escape;

#[cfg_attr(blood, blood::expose)]
pub use upstream::CaptureLocations;
#[cfg_attr(blood, blood::expose)]
pub use upstream::CaptureMatches;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::CaptureNames;
#[cfg_attr(blood, blood::expose(traits = [Index], with = [extract(N = 1), extract(N = 2), extract(N = 3)]))]
pub use upstream::Captures;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Match;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Matches;
/// A replacement is anything that is a `Replacer`: a text in which `$1` and `$name` stand for groups, a closure
/// (`replace_fn_mut`), or a text as it is (`replace_no_expand`).
#[cfg_attr(blood, blood::expose(with = [
    replace(R = _), replace(R = FnMut), replace(R = NoExpand),
    replace_all(R = _), replace_all(R = FnMut), replace_all(R = NoExpand),
    replacen(R = _), replacen(R = FnMut), replacen(R = NoExpand),
]))]
pub use upstream::Regex;
#[cfg_attr(blood, blood::expose)]
pub use upstream::NoExpand;
#[cfg_attr(blood, blood::expose)]
pub use upstream::RegexBuilder;
#[cfg_attr(blood, blood::expose(with = [new(S = String)]))]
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
    // The traits that the marks name.
    #[allow(unused_imports)]
    use super::*;
    use ::upstream as crate_;
    use crate_::bytes;

    #[cfg_attr(blood, blood::expose(with = [
        replace(R = &[u8]), replace(R = FnMut), replace(R = BytesNoExpand),
        replace_all(R = &[u8]), replace_all(R = FnMut), replace_all(R = BytesNoExpand),
        replacen(R = &[u8]), replacen(R = FnMut), replacen(R = BytesNoExpand),
    ]))]
    pub type BytesRegex = bytes::Regex;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesNoExpand<'s> = bytes::NoExpand<'s>;
    #[cfg_attr(blood, blood::expose)]
    pub type BytesRegexBuilder = bytes::RegexBuilder;
    #[cfg_attr(blood, blood::expose)]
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
    #[cfg_attr(blood, blood::expose(with = [new(S = String)]))]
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
