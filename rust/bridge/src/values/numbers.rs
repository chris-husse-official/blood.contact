//! Numbers of 128 bits are `std.U128` and `std.I128`.

use std::collections::{BTreeMap, HashMap};

super::everywhere! { u128: wide wide_maybe wide_pair wide_all wide_lent wide_asked wide_kept wide_awaited WideHolder wide_held wide_changed }
super::everywhere! { i128: signed signed_maybe signed_pair signed_all signed_lent signed_asked signed_kept signed_awaited SignedHolder signed_held signed_changed }

#[cfg_attr(blood, blood::visible)]
pub fn wide_product(a: u64, b: u64) -> u128 {
    u128::from(a) * u128::from(b)
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_text(a: u128, b: i128) -> String {
    format!("{a} {b}")
}

/// As keys, which Blood hashes and orders by itself.
#[cfg_attr(blood, blood::visible)]
pub fn wide_keys(a: HashMap<u128, i128>) -> BTreeMap<i128, u128> {
    a.into_iter().map(|(k, v)| (v, k)).collect()
}

/// Its alignment is that of 16 bytes here.
#[cfg_attr(blood, blood::visible)]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WideRow {
    pub n: u128,
    pub m: u8,
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_sum(rows: &[WideRow]) -> u128 {
    rows.iter().map(|row| row.n + u128::from(row.m)).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn wide_beside<T>(x: T, n: u128) -> (T, u128) {
    (x, n)
}
