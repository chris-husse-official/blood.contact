//! Bounds with traits of `std` that Blood has no counterpart of: the bridge says how they follow from a trait that types of Blood
//! implement.

use std::fmt;
use std::iter::Sum;
use std::ops::{BitAnd, Neg};

/// What adds up to something, and can be told by a number.
#[cfg_attr(blood, blood::visible)]
pub trait Points: Sized {
    fn and(self, other: Self) -> Self;
    fn without(&self) -> Self;
    fn worth(&self) -> u8;
    fn digits(&self) -> String;
}

/// The `impl`s for values of Blood.
#[cfg(blood)]
mod by_blood {
    use super::*;
    use crate::__blood_any::Any;
    use std::cmp::Ordering;

    impl<const N: usize, const P: usize> BitAnd for Any<N, P>
    where
        Self: Points,
    {
        type Output = Self;
        fn bitand(self, other: Self) -> Self {
            self.and(other)
        }
    }
    impl<const N: usize, const P: usize> Neg for Any<N, P>
    where
        Self: Points,
    {
        type Output = Self;
        fn neg(self) -> Self {
            self.without()
        }
    }
    impl<const N: usize, const P: usize> Sum for Any<N, P>
    where
        Self: Points + Default,
    {
        fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
            all.fold(Self::default(), Self::and)
        }
    }
    impl<const N: usize, const P: usize> PartialEq<u8> for Any<N, P>
    where
        Self: Points,
    {
        fn eq(&self, other: &u8) -> bool {
            self.worth() == *other
        }
    }
    impl<const N: usize, const P: usize> PartialOrd<u8> for Any<N, P>
    where
        Self: Points,
    {
        fn partial_cmp(&self, other: &u8) -> Option<Ordering> {
            self.worth().partial_cmp(other)
        }
    }
    impl<const N: usize, const P: usize> fmt::LowerHex for Any<N, P>
    where
        Self: Points,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad_integral(true, "0x", &self.digits())
        }
    }
    impl<const N: usize, const P: usize> fmt::Pointer for Any<N, P>
    where
        Self: Points,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "at {}", self.digits())
        }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn points_sum<T: Sum<T>>(all: Vec<T>) -> T {
    all.into_iter().sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn points_back<T: Neg<Output = T> + BitAnd<T, Output = T>>(a: T, b: T) -> T {
    -a & b
}

#[cfg_attr(blood, blood::visible)]
pub fn points_above<T: PartialOrd<u8>>(all: Vec<T>, least: u8) -> Vec<T> {
    all.into_iter().filter(|one| *one >= least && *one != 200).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn points_hex<T: fmt::LowerHex + fmt::Pointer>(all: &[T]) -> String {
    all.iter().map(|one| format!("{one:#06x} {:p}", *one)).collect::<Vec<_>>().join(", ")
}

/// Adds up what it gets, and keeps it.
pub struct Tally<T>(Option<T>);

#[cfg_attr(blood, blood::expose)]
pub type TallyOf<T: BitAnd<T, Output = T> + Clone + PartialOrd<u8>> = Tally<T>;

impl<T: BitAnd<T, Output = T> + Clone + PartialOrd<u8>> Tally<T> {
    pub fn new() -> Self {
        Tally(None)
    }
    pub fn add(&mut self, one: T) {
        self.0 = Some(match self.0.take() {
            Some(before) => before & one,
            None => one,
        });
    }
    pub fn total(&self) -> Option<&T> {
        self.0.as_ref()
    }
    pub fn is_below(&self, most: u8) -> bool {
        self.0.as_ref().is_none_or(|all| *all < most)
    }
}
