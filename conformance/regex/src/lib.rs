//! Exposes the types of `regex` as they are. Nearly all of them borrow: from the regex, from the text or from both.
//! The functions here are for what is generic, and for the tests.

#[cfg_attr(blood, blood::expose)]
pub use regex::Regex;

#[cfg_attr(blood, blood::expose)]
pub use regex::Match;

#[cfg_attr(blood, blood::expose)]
pub use regex::Matches;

#[cfg_attr(blood, blood::expose)]
pub use regex::Captures;

#[cfg_attr(blood, blood::expose)]
pub use regex::CaptureMatches;

#[cfg_attr(blood, blood::expose)]
pub use regex::Split;

#[cfg_attr(blood, blood::expose)]
pub use regex::CaptureNames;

#[cfg_attr(blood, blood::expose)]
pub use regex::SubCaptureMatches;

#[cfg_attr(blood, blood::expose)]
pub use regex::SplitN;

/// Its setters return the `&mut` they are called on.
#[cfg_attr(blood, blood::expose)]
pub use regex::RegexBuilder;

/// `Regex::replace_all` for a replacement in the form `$1` or `$name`. Blood gets a text of its own.
#[cfg_attr(blood, blood::visible)]
pub fn replace_all<'h>(regex: &Regex, haystack: &'h str, replacement: &str) -> std::borrow::Cow<'h, str> {
    regex.replace_all(haystack, replacement)
}

/// `Regex::replace_all` with a closure. That function takes anything that is a `Replacer`, so its signature doesn't say
/// that a closure will do.
#[cfg_attr(blood, blood::visible)]
pub fn replace_all_with(
    regex: &Regex,
    haystack: &str,
    replacement: impl FnMut(&Captures<'_>) -> String,
) -> String {
    regex.replace_all(haystack, replacement).into_owned()
}

/// Where all matches start and end, found by a loop that never leaves Rust.
#[cfg_attr(blood, blood::visible)]
pub fn oracle_find_all(regex: &Regex, haystack: &str) -> Vec<u64> {
    regex.find_iter(haystack).flat_map(|m| [m.start() as u64, m.end() as u64]).collect()
}
