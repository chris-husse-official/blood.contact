//! Whole numbers as themselves: `#[blood::expose(exact = [u64])] pub type Heap<T: Ord> = BinaryHeap<T>`.
//!
//! [`crate::erased`] has one Rust type for all types of Blood, and asks Blood whenever Rust compares or hashes a value.
//! For a number that is most of the work. So a crate can ask for its containers to be compiled for some numbers, too:
//! `BinaryHeap<u64>` next to `BinaryHeap<Any<..>>`. Blood's side is the same, and nobody who uses the library sees a
//! difference: the wrappers get the size of a value, and a number with a type of its own in Rust counts as a size.
//!
//! This holds for the whole library and not only for the type with the mark: a function that takes a `Heap<T>` and a
//! `Queue<T>` has one `T` for both.
//!
//! Only whole numbers can do it. They are the same bytes on both sides, and have an order and a hash in both. A text
//! would have to move from Blood's memory to Rust's, which costs more than it saves.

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

/// What the wrappers do with a value for a type parameter, whichever type stands for it. `@SERDE@` is for the crates in
/// which Rust writes or reads such values.
const VALUE: &str = "
    use crate::__blood_any::Any;

    trait Value:
        rt::clone::Clone + rt::cmp::Eq + rt::cmp::Ord + rt::hash::Hash
        + rt::marker::Send + rt::marker::Sync + rt::marker::Unpin@SERDE@ + 'static
    {
        const WORDS: usize;
        unsafe fn take(glue: u64, from: *const u64) -> Self;
        #[inline(always)]
        unsafe fn lent(glue: u64, from: *const u64) -> rt::mem::ManuallyDrop<Self> {
            rt::mem::ManuallyDrop::new(unsafe { Self::take(glue, from) })
        }
        unsafe fn give(self, to: *mut u64) -> u64;
        unsafe fn give_all(self, to: *mut u64);
        fn address(&self) -> u64;
        fn address_mut(&mut self) -> u64;
    }

    impl<const N: usize, const P: usize> Value for Any<N, P> {
        const WORDS: usize = N;
        #[inline(always)]
        unsafe fn take(glue: u64, from: *const u64) -> Self { unsafe { Any::take(glue, from) } }
        #[inline(always)]
        unsafe fn give(self, to: *mut u64) -> u64 { unsafe { Any::give(self, to) } }
        #[inline(always)]
        unsafe fn give_all(self, to: *mut u64) { unsafe { Any::give_all(self, to) } }
        #[inline(always)]
        fn address(&self) -> u64 { Any::address(self) }
        #[inline(always)]
        fn address_mut(&mut self) -> u64 { Any::address_mut(self) }
    }
";

/// The same for a number, which is the first bytes of its one word: every target that Blood has is little-endian.
const NUMBER: &str = "
    impl Value for @NUMBER@ {
        const WORDS: usize = 1;
        #[inline(always)]
        unsafe fn take(_: u64, from: *const u64) -> Self { unsafe { from.cast::<Self>().read() } }
        #[inline(always)]
        unsafe fn give(self, _: *mut u64) -> u64 { self as u64 }
        #[inline(always)]
        unsafe fn give_all(self, to: *mut u64) { unsafe { to.write(self as u64) } }
        #[inline(always)]
        fn address(&self) -> u64 { self as *const Self as usize as u64 }
        #[inline(always)]
        fn address_mut(&mut self) -> u64 { self as *mut Self as usize as u64 }
    }
";

/// The part of the wrappers that says what a value can do, for a library with these `exact` types.
pub fn source(exact: &[usize], uses_serde: bool) -> String {
    let serde = if uses_serde { " + serde::Serialize + serde::de::DeserializeOwned" } else { "" };
    let mut source = VALUE.replace("@SERDE@", serde);
    for name in exact.iter().filter_map(|size| name(*size)) {
        source += &NUMBER.replace("@NUMBER@", name);
    }
    source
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
