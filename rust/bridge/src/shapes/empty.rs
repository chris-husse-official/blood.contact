//! An enum without variants: there is no value of it, so it says that something never happens.

use std::convert::Infallible;

#[cfg_attr(blood, blood::visible)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Nobody {}

impl std::fmt::Display for Nobody {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

/// One that can hold it has one way less.
#[cfg_attr(blood, blood::visible)]
pub struct EmptySeat {
    pub number: u8,
    pub taken_by: Option<Nobody>,
}

#[cfg_attr(blood, blood::visible)]
pub fn empty_never_fails(n: u8) -> Result<u8, Nobody> {
    Ok(n + 1)
}

#[cfg_attr(blood, blood::visible)]
pub fn empty_always_fails(n: u8) -> Result<Nobody, String> {
    Err(format!("no {n}"))
}

#[cfg_attr(blood, blood::visible)]
pub fn empty_seats(seats: Vec<EmptySeat>, all: Vec<Nobody>, one: Option<Nobody>) -> (Vec<EmptySeat>, Vec<Nobody>, Option<Nobody>) {
    (seats, all, one)
}

#[cfg_attr(blood, blood::visible)]
pub fn empty_closure(ask: impl Fn(Option<Nobody>) -> Result<u8, Nobody>) -> u8 {
    match ask(None) {
        Ok(n) => n,
    }
}

#[cfg_attr(blood, blood::expose)]
pub use std::convert::Infallible as NeverFails;

/// That of the standard library.
#[cfg_attr(blood, blood::visible)]
pub fn empty_infallible(n: u8, no: Option<Infallible>) -> Result<(u8, Vec<Infallible>), Infallible> {
    assert!(no.is_none());
    Ok((n, Vec::new()))
}
