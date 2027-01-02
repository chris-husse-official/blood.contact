//! `NonZero<T>` is the number.

use std::num::{NonZero, NonZeroI8, NonZeroUsize};

super::everywhere! { NonZero<u32>: nz nz_maybe nz_pair nz_all nz_lent nz_asked nz_kept nz_awaited NzHolder nz_held nz_changed }

#[cfg_attr(blood, blood::visible)]
pub fn nz_sizes(a: NonZeroUsize, b: NonZeroI8, c: NonZero<u64>, d: NonZero<isize>) -> (NonZeroUsize, NonZeroI8, NonZero<u64>, NonZero<isize>) {
    (a, b, c, d)
}

/// A value of Blood's next to one.
#[cfg_attr(blood, blood::visible)]
pub fn nz_beside<T>(x: T, n: NonZero<u16>) -> (T, NonZero<u16>) {
    (x, n)
}

/// C lays this out as Blood does, but not every number in it is one here.
#[cfg_attr(blood, blood::visible)]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NzRow {
    pub n: NonZero<u32>,
    pub m: u32,
}

#[cfg_attr(blood, blood::visible)]
pub fn nz_sum(rows: &[NzRow]) -> u32 {
    rows.iter().map(|row| row.n.get() + row.m).sum()
}

/// A name of the crate's own makes it an object.
#[cfg_attr(blood, blood::expose(methods = [new, get]))]
pub type NzNamed = NonZero<i64>;

#[cfg_attr(blood, blood::visible)]
pub fn nz_named(x: NzNamed) -> NzNamed {
    x
}
