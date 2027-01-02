//! Closures that are in the type of what a function gives, as in `Vec::extract_if`.

use crate::calls::Item;

/// Takes out of the list what the closure says.
pub struct Picks<'a, T, F> {
    from: &'a mut Vec<T>,
    at: usize,
    is_wanted: F,
}

impl<T, F: FnMut(&mut T) -> bool> Iterator for Picks<'_, T, F> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        while self.at < self.from.len() {
            if (self.is_wanted)(&mut self.from[self.at]) {
                return Some(self.from.remove(self.at));
            }
            self.at += 1;
        }
        None
    }
}

pub struct Stock<T> {
    all: Vec<T>,
}

impl<T> Stock<T> {
    pub fn new(all: Vec<T>) -> Self {
        Stock { all }
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn into_all(self) -> Vec<T> {
        self.all
    }
    /// The type of the closure is a part of the result's.
    pub fn pick<F: FnMut(&mut T) -> bool>(&mut self, is_wanted: F) -> Picks<'_, T, F> {
        Picks { from: &mut self.all, at: 0, is_wanted }
    }
}

#[cfg_attr(blood, blood::expose)]
pub type InTypeStock<T> = Stock<T>;
#[cfg_attr(blood, blood::expose)]
pub type InTypePicks<'a, T> = Picks<'a, T, Box<dyn FnMut(&mut T) -> bool + 'a>>;

/// Runs a closure on each number, and has nothing open in its type.
pub struct Steps<F> {
    at: u64,
    step: F,
}

impl<F: Fn(u64) -> Item> Steps<F> {
    pub fn step(&mut self) -> Item {
        self.at += 1;
        (self.step)(self.at)
    }
}

#[cfg_attr(blood, blood::expose)]
pub type InTypeSteps = Steps<Box<dyn Fn(u64) -> Item + Send>>;

#[cfg_attr(blood, blood::visible)]
pub fn in_type_steps<F: Fn(u64) -> Item + Send + 'static>(from: u64, step: F) -> Option<Steps<F>> {
    (from < 100).then_some(Steps { at: from, step })
}
