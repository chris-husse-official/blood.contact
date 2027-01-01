//! Errors that are no struct or enum.

use std::collections::VecDeque;

/// Something that Rust keeps, and which an error can be.
#[derive(Debug)]
#[cfg_attr(blood, blood::visible)]
pub struct Ticket(String);

impl Ticket {
    pub fn name(&self) -> &str {
        &self.0
    }
    /// The error is the object itself, as `Arc::try_unwrap` has it.
    pub fn redeem(self, name: &str) -> Result<usize, Ticket> {
        if self.0 == name { Ok(self.0.len()) } else { Err(self) }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn ticket(name: &str) -> Result<Ticket, u8> {
    if name.is_empty() { Err(7) } else { Ok(Ticket(name.into())) }
}

/// An object on both sides.
#[cfg_attr(blood, blood::visible)]
pub fn either(name: &str, good: bool) -> Result<Ticket, Ticket> {
    if good { Ok(Ticket(name.into())) } else { Err(Ticket(name.into())) }
}

/// As `<[u64]>::binary_search`.
#[cfg_attr(blood, blood::visible)]
pub fn search(list: &[u64], x: u64) -> Result<usize, usize> {
    list.binary_search(&x)
}

#[cfg_attr(blood, blood::visible)]
pub fn nothing(fails: bool) -> Result<(), ()> {
    if fails { Err(()) } else { Ok(()) }
}

#[cfg_attr(blood, blood::visible)]
pub fn pair(fails: bool) -> Result<u8, (usize, bool)> {
    if fails { Err((9, true)) } else { Ok(1) }
}

#[cfg_attr(blood, blood::visible)]
pub fn list(fails: bool) -> Result<Vec<u64>, Vec<u8>> {
    if fails { Err(vec![1, 2, 3]) } else { Ok(vec![4, 5]) }
}

/// A list with an end, which gives a value back that has no place.
pub struct Bounded<T>(VecDeque<T>, usize);

#[cfg_attr(blood, blood::expose)]
pub type Small<T: PartialEq> = Bounded<T>;

impl<T> Bounded<T> {
    pub fn new(most: usize) -> Self {
        Bounded(VecDeque::new(), most)
    }
    pub fn try_push(&mut self, value: T) -> Result<(), T> {
        if self.0.len() == self.1 { Err(value) } else { Ok(self.0.push_back(value)) }
    }
    /// The old value, or where an equal one is, with the new one.
    pub fn replace(&mut self, i: usize, value: T) -> Result<T, (usize, T)>
    where
        T: PartialEq,
    {
        match self.0.iter().position(|old| *old == value) {
            Some(at) if at != i => Err((at, value)),
            _ => Ok(std::mem::replace(&mut self.0[i], value)),
        }
    }
    /// What did not fit.
    pub fn fill(&mut self, mut values: Vec<T>) -> Result<usize, Vec<T>> {
        let rest = values.split_off(values.len().min(self.1 - self.0.len()));
        self.0.extend(values);
        if rest.is_empty() { Ok(self.0.len()) } else { Err(rest) }
    }
}
