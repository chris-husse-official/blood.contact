//! Closures of Blood's that get and give values of any type of Blood's.

use std::cmp::Ordering;
use std::thread::JoinHandle;

/// `Vec` itself: `retain`, `retain_mut`, `resize_with`, `pop_if`, `dedup_by`, `dedup_by_key`.
#[cfg_attr(blood, blood::expose)]
pub type List<T> = Vec<T>;

// These are methods of slices.

#[cfg_attr(blood, blood::visible)]
pub fn sort_by_key<T, K: Ord>(list: &mut List<T>, key: impl FnMut(&T) -> K) {
    list.sort_by_key(key);
}

#[cfg_attr(blood, blood::visible)]
pub fn sort_by<T>(list: &mut List<T>, compare: &mut dyn FnMut(&T, &T) -> Ordering) {
    list.sort_by(compare);
}

// And these are methods of iterators.

#[cfg_attr(blood, blood::visible)]
pub fn map<T, U>(list: List<T>, f: impl FnMut(T) -> U) -> List<U> {
    list.into_iter().map(f).collect()
}

/// Stops at the first `None`, and drops the rest.
#[cfg_attr(blood, blood::visible)]
pub fn map_while<T, U>(list: List<T>, f: impl FnMut(T) -> Option<U>) -> List<U> {
    list.into_iter().map_while(f).collect()
}

/// Stops at the first error, and drops what there is so far.
#[cfg_attr(blood, blood::visible)]
pub fn try_map<T, U>(list: List<T>, f: impl FnMut(T) -> Result<U, String>) -> Result<List<U>, String> {
    list.into_iter().map(f).collect()
}

/// The same with an error of Blood's.
#[cfg_attr(blood, blood::visible)]
pub fn check_all<T, E>(list: &List<T>, check: impl FnMut(&T) -> Result<(), E>) -> Option<E> {
    list.iter().map(check).find_map(Result::err)
}

#[cfg_attr(blood, blood::visible)]
pub fn fold<T, A>(list: &List<T>, start: A, f: impl FnMut(A, &T) -> A) -> A {
    list.iter().fold(start, f)
}

#[cfg_attr(blood, blood::visible)]
pub fn unfold<T, S>(start: S, mut next: impl FnMut(&mut S) -> Option<T>) -> List<T> {
    let mut state = start;
    std::iter::from_fn(|| next(&mut state)).collect()
}

/// Gives the closure what is there, or nothing.
#[cfg_attr(blood, blood::visible)]
pub fn change_last<T>(list: &mut List<T>, f: impl FnOnce(Option<T>) -> Option<T>) {
    let last = list.pop();
    list.extend(f(last));
}

// ---- closures that Rust keeps

/// `std::thread::spawn`
#[cfg_attr(blood, blood::expose(methods = [is_finished]))]
pub type Job<T> = JoinHandle<T>;

#[cfg_attr(blood, blood::visible)]
pub fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
    std::thread::spawn(work)
}

#[cfg_attr(blood, blood::visible)]
pub fn finish<T>(job: Job<T>) -> Option<T> {
    job.join().ok()
}

/// What happens to a value, in the order in which it was said: each closure may change it.
#[cfg_attr(blood, blood::expose)]
pub type Steps<T> = Pipeline<T>;

pub struct Pipeline<T>(Vec<Box<dyn FnMut(&mut T) + Send>>);

impl<T> Pipeline<T> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Pipeline(Vec::new())
    }
    pub fn then(&mut self, step: Box<dyn FnMut(&mut T) + Send>) {
        self.0.push(step);
    }
    pub fn run(&mut self, value: T) -> T {
        self.0.iter_mut().fold(value, |mut value, step| {
            step(&mut value);
            value
        })
    }
}
