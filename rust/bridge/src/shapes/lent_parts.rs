//! Borrowed texts and lists inside of something that the function takes.

use std::collections::BTreeMap;

/// The pairs as they stand in the address of a page.
#[cfg_attr(blood, blood::visible)]
pub fn query(pairs: &[(&str, &str)], flags: Vec<&str>) -> String {
    let pairs = pairs.iter().map(|(name, value)| format!("{name}={value}"));
    pairs.chain(flags.into_iter().map(String::from)).collect::<Vec<_>>().join("&")
}

/// Every kind of part: absent, its own, numbers, and lists in lists.
#[cfg_attr(blood, blood::visible)]
pub fn lent_kinds(
    all: &[(Option<&str>, String, char, Vec<f32>)],
    one: Option<(&str, u8)>,
    blocks: &Vec<&[u8]>,
    some: Option<&[&str]>,
    counts: &BTreeMap<(&str, u8), Vec<&[u32]>>,
) -> String {
    format!("{all:?} {one:?} {blocks:?} {some:?} {counts:?}")
}

/// What it gives is a copy for Blood, and borrows from the list until then.
#[cfg_attr(blood, blood::visible)]
pub fn longest_texts<'a>(all: &'a [(&'a str, u8)]) -> Option<Vec<&'a str>> {
    let most = all.iter().map(|(text, _)| text.len()).max()?;
    Some(all.iter().filter(|(text, _)| text.len() == most).map(|(text, _)| *text).collect())
}
