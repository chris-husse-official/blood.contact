//! Closures that give a borrow of what they get.

use crate::calls::{Bag, Item, Part};

#[cfg_attr(blood, blood::visible)]
pub fn lends_text(bag: &Bag, mut f: impl FnMut(&Item) -> &str) -> String {
    bag.items.iter().map(|item| f(item)).collect::<Vec<_>>().join(",")
}

/// What the closure gives is what the function gives.
#[cfg_attr(blood, blood::visible)]
pub fn lends_part(text: &str, f: impl FnOnce(&str) -> &str) -> &str {
    f(text)
}

#[cfg_attr(blood, blood::visible)]
pub fn lends_maybe<'t>(text: &'t str, f: impl Fn(&str, u64) -> Option<&str>) -> Option<&'t str> {
    (0..9).find_map(|i| f(text, i))
}

#[cfg_attr(blood, blood::visible)]
pub fn lends_list(list: &[u64], f: &dyn Fn(&[u64]) -> &[u64]) -> u64 {
    f(f(list)).iter().sum()
}

/// The closure gets an `Option` of a borrow, and gives one.
#[cfg_attr(blood, blood::visible)]
pub fn lends_again(list: &[u64], f: impl Fn(Option<&[u64]>) -> Option<&[u64]>) -> u64 {
    f(f(Some(list))).map_or(0, |list| list.iter().sum())
}

#[cfg_attr(blood, blood::visible)]
pub fn lends_object<'b>(bag: &'b Bag, f: impl Fn(&Bag) -> Option<&Item>) -> Option<&'b Item> {
    f(bag)
}

#[cfg_attr(blood, blood::visible)]
pub fn lends_or(text: &str, f: impl Fn(&str) -> Result<&str, String>) -> Result<String, String> {
    text.split(' ').map(f).collect::<Result<Vec<_>, _>>().map(|all| all.concat())
}

/// An object that borrows.
#[cfg_attr(blood, blood::visible)]
pub fn lends_made(text: &str, f: impl Fn(&str) -> Part<'_>) -> u64 {
    f(text).text().len() as u64
}

#[cfg_attr(blood, blood::visible)]
pub fn lends_made_of(text: &str) -> Part<'_> {
    Part { text, at: 1 }
}

/// Keeps it for as long as the program runs.
#[cfg_attr(blood, blood::visible)]
pub fn lends_static(f: impl Fn(u64) -> &'static str) -> String {
    let all: Vec<&'static str> = (0..3).map(f).collect();
    all.concat()
}

/// Rust may keep this one. It takes its state with it.
#[cfg_attr(blood, blood::visible)]
pub fn lends_kept(text: &str, f: Box<dyn FnOnce(&str) -> &str + Send>) -> String {
    f(text).to_uppercase()
}
