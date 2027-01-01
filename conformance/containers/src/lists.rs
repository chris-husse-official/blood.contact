//! Lists of Blood's values: taken over, looked at, changed in place and given away.

use rayon::prelude::*;
use std::collections::{BinaryHeap, VecDeque};

/// `u64` is kept as itself: a list of these is the same one in both languages.
#[cfg_attr(blood, blood::expose(exact = [u64]))]
pub type Queue<T> = VecDeque<T>;

/// `into_vec`, `into_sorted_vec` and `as_slice` are its own.
#[cfg_attr(blood, blood::expose)]
pub type Heap<T: Ord> = BinaryHeap<T>;

#[cfg_attr(blood, blood::visible)]
pub fn queued<T>(values: Vec<T>) -> Queue<T> {
    values.into()
}

#[cfg_attr(blood, blood::visible)]
pub fn drained<T>(queue: Queue<T>) -> Vec<T> {
    queue.into()
}

/// The first `at` values, and the others.
#[cfg_attr(blood, blood::visible)]
pub fn halves<T>(mut values: Vec<T>, at: usize) -> (Vec<T>, Vec<T>) {
    let rest = values.split_off(at.min(values.len()));
    (values, rest)
}

/// All lists as one, and `None` if there is no value.
#[cfg_attr(blood, blood::visible)]
pub fn joined<T>(first: Option<Vec<T>>, others: [Vec<T>; 2]) -> Option<Vec<T>> {
    let all: Vec<T> = first.into_iter().chain(others).flatten().collect();
    (!all.is_empty()).then_some(all)
}

/// Copies the values.
#[cfg_attr(blood, blood::visible)]
pub fn extend_from_slice<T: Clone>(values: &mut Vec<T>, more: &[T]) {
    values.extend_from_slice(more);
}

/// Drops all but the first `len` values.
#[cfg_attr(blood, blood::visible)]
pub fn truncate<T>(values: &mut Vec<T>, len: usize) {
    values.truncate(len);
}

#[cfg_attr(blood, blood::visible)]
pub fn position<T: PartialEq>(values: Option<&[T]>, value: &T) -> Option<usize> {
    values?.iter().position(|x| x == value)
}

/// Sorts on all cores.
#[cfg_attr(blood, blood::visible)]
pub fn par_sort<T: Ord + Send>(values: &mut [T]) {
    values.par_sort();
}

/// Puts copies of `value` into the first `count` places, and drops what is there.
#[cfg_attr(blood, blood::visible)]
pub fn fill<T: Clone>(values: &mut [T], value: T, count: usize) {
    values[..count].fill(value);
}

/// Gives each value to the closure, and takes a list for it.
#[cfg_attr(blood, blood::visible)]
pub fn flat_map<T, U>(values: Vec<T>, each: impl FnMut(T) -> Vec<U>) -> Vec<U> {
    values.into_iter().flat_map(each).collect()
}

/// Panics with two lists in its hands, and catches that itself.
#[cfg_attr(blood, blood::visible)]
pub fn caught<T>(values: Vec<T>, changed: &mut [T]) -> bool {
    changed.reverse();
    // Where a panic ends the program, there is none to catch.
    if cfg!(panic = "abort") {
        return true;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let values = values;
        std::panic::panic_any(values.len());
    }))
    .is_err()
}

/// Values by the page.
pub struct Paged<T> {
    values: Vec<T>,
    size: usize,
}

impl<T> Paged<T> {
    pub fn new(values: Vec<T>, size: usize) -> Self {
        Paged { values, size }
    }

    pub fn page(&self, number: usize) -> Option<&[T]> {
        self.values.chunks(self.size).nth(number)
    }

    pub fn all(&self) -> &Vec<T> {
        &self.values
    }

    pub fn pages(&self) -> Pages<'_, T> {
        self.values.chunks(self.size)
    }

    /// Gives each page to the closure.
    pub fn for_each_page(&self, mut each: impl FnMut(&[T])) {
        self.pages().for_each(&mut each);
    }
}

#[cfg_attr(blood, blood::expose)]
pub type Book<T> = Paged<T>;

#[cfg_attr(blood, blood::expose)]
pub type Pages<'a, T> = std::slice::Chunks<'a, T>;

/// The closure runs while Rust still looks at the values: `f` gets copies of them.
#[cfg_attr(blood, blood::visible)]
pub fn each_copy<T: Clone>(one: &T, list: &[T], some: Option<&[T]>, changed: &mut [T], mut f: impl FnMut(T)) {
    changed.reverse();
    for value in [one].into_iter().chain(list).chain(some.unwrap_or_default()).chain(&*changed) {
        f(value.clone());
    }
}
