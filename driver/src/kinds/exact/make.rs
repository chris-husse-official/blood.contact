//! Its code in the wrappers, and its part of the view.

use super::runtime::NUMBER;
use rustc_middle::ty::{Ty, TyCtxt};
use std::fmt::Write;

const NUMBERS: [&str; 8] = ["u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64"];

/// The sizes from here on are those of the [`NUMBERS`].
const FIRST: usize = 16;

/// What counts as the size of the type with this name.
pub fn size(name: &str) -> Option<usize> {
    NUMBERS.iter().position(|n| *n == name).map(|i| FIRST + i)
}

/// The type with this size, if it is one of the [`NUMBERS`].
pub fn name(size: usize) -> Option<&'static str> {
    size.checked_sub(FIRST).map(|i| NUMBERS[i])
}

pub fn ty(tcx: TyCtxt<'_>, size: usize) -> Option<Ty<'_>> {
    let all = &tcx.types;
    let all = [all.u8, all.u16, all.u32, all.u64, all.i8, all.i16, all.i32, all.i64];
    size.checked_sub(FIRST).map(|i| all[i])
}

/// The types in the view, each with its size.
pub fn json(exact: &[usize]) -> String {
    let mut all = String::new();
    for size in exact {
        let comma = if all.is_empty() { "" } else { ", " };
        let name = name(*size).expect("the size of a number");
        write!(all, r#"{comma}{{"type": "{name}", "size": {size}}}"#).unwrap();
    }
    format!("[{all}]")
}

/// The part of the wrappers that says what these types can do as values for a type parameter.
pub fn source(exact: &[usize]) -> String {
    exact.iter().filter_map(|size| name(*size)).map(|name| NUMBER.replace("@NUMBER@", name)).collect()
}
