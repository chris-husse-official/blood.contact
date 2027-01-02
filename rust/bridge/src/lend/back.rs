//! Functions that give back a value that they were lent, or some of a list.

#[cfg_attr(blood, blood::visible)]
pub fn larger_of<'a, T: Ord>(a: &'a T, b: &'a T) -> &'a T {
    if a >= b { a } else { b }
}

#[cfg_attr(blood, blood::visible)]
pub fn first_of<T>(values: &[T]) -> Option<&T> {
    values.first()
}

#[cfg_attr(blood, blood::visible)]
pub fn half_of<T>(values: &[T]) -> &[T] {
    &values[values.len() / 2..]
}

#[cfg_attr(blood, blood::visible)]
pub fn largest_or<'a, T: Ord>(values: &'a [T], or: &'a T) -> &'a T {
    values.iter().max().unwrap_or(or)
}

#[cfg_attr(blood, blood::visible)]
pub fn smallest_and_largest<T: Ord>(values: &[T]) -> Option<(&T, &T)> {
    Some((values.iter().min()?, values.iter().max()?))
}

#[cfg_attr(blood, blood::visible)]
pub fn parted_at<T>(values: &[T], at: usize) -> (&[T], &[T]) {
    values.split_at(at)
}

/// The one that is there, or what was looked for.
#[cfg_attr(blood, blood::visible)]
pub fn found<'a, T: Eq>(values: &'a [T], value: &'a T) -> Result<&'a T, &'a T> {
    values.iter().find(|one| *one == value).ok_or(value)
}

/// Of two type parameters, it is always clear which value it is.
#[cfg_attr(blood, blood::visible)]
pub fn key_of<'a, K, V>(key: &'a K, _value: &'a V) -> &'a K {
    key
}

/// Rust may copy these, and a copy that it keeps for ever is none of Blood's.
#[cfg_attr(blood, blood::visible)]
pub fn kept_or_lent<T: Copy + 'static>(value: &T, keep: bool) -> &T {
    if keep { Box::leak(Box::new(*value)) } else { value }
}

/// Has values of its own, and lends these as well as what it is asked with.
pub struct Shelf<T> {
    all: Vec<T>,
}

#[cfg_attr(blood, blood::expose)]
pub type BackShelf<T: Eq> = Shelf<T>;

impl<T: Eq> Shelf<T> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Shelf { all: Vec::new() }
    }
    pub fn put(&mut self, value: T) {
        self.all.push(value);
    }
    pub fn get_or<'a>(&'a self, value: &'a T) -> &'a T {
        self.all.iter().find(|one| *one == value).unwrap_or(value)
    }
    /// What is there from `at` on, or else `or`.
    pub fn from_or<'a>(&'a self, at: usize, or: &'a [T]) -> &'a [T] {
        self.all.get(at..).unwrap_or(or)
    }
}

/// Rust writes each value, and gives one back.
#[cfg_attr(blood, blood::visible)]
pub fn longest_written<'a, T: serde::Serialize>(values: &'a [T], or: &'a T) -> &'a T {
    values.iter().max_by_key(|value| serde_json::to_string(value).map_or(0, |text| text.len())).unwrap_or(or)
}
