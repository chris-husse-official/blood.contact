//! What Blood's values do in Rust.

use std::slice;

/// A float that is no number is in no order.
#[cfg_attr(blood, blood::visible)]
pub fn form_sorted<T: PartialOrd>(list: &[T]) -> bool {
    list.is_sorted()
}

/// The same for what holds them, and for what a closure gives.
#[cfg_attr(blood, blood::visible)]
pub fn sorted_by_key<T, K: PartialOrd>(list: &[T], key: impl FnMut(&T) -> K) -> bool {
    list.is_sorted_by_key(key)
}

/// Who asks for a total order gets one: `sort` may panic without.
#[cfg_attr(blood, blood::visible)]
pub fn sort<T: Ord>(mut list: Vec<T>) -> Vec<T> {
    list.sort();
    list
}

/// A type that borrows, from nothing if it is the default.
#[cfg_attr(blood, blood::expose)]
pub type Items<'a, T> = slice::Iter<'a, T>;

#[cfg_attr(blood, blood::visible)]
pub fn items<T>(list: &Plenty<T>) -> Items<'_, T> {
    list.0.iter()
}

pub struct Many<T>(Vec<T>);

#[cfg_attr(blood, blood::expose)]
pub type Plenty<T> = Many<T>;

impl<T> Many<T> {
    pub fn of(list: Vec<T>) -> Self {
        Many(list)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn no_text<'a>() -> Option<&'a str> {
    Some("for as long as you like")
}
