//! What a closure of Blood's gets and gives: one function for each form that is not in `mod.rs`.

use crate::calls::Item;
use std::borrow::Cow;

/// A `Copy` type with private fields.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct CallBits {
    bits: u64,
}

impl CallBits {
    pub fn new(bits: u64) -> CallBits {
        CallBits { bits }
    }
    pub fn bits(&self) -> u64 {
        self.bits
    }
}

/// The same with more bytes than a call has registers for.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct CallWideBits([u64; 6]);

impl CallWideBits {
    pub fn new(from: u64) -> CallWideBits {
        CallWideBits(std::array::from_fn(|i| from + i as u64))
    }
    pub fn sum(&self) -> u64 {
        self.0.iter().sum()
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_bits(start: CallBits, n: u64, f: impl Fn(CallBits) -> CallBits) -> u64 {
    (0..n).fold(start, |bits, _| f(bits)).bits
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_wide_bits(f: impl Fn(u64) -> Option<CallWideBits>) -> Vec<u64> {
    (0..4).filter_map(f).map(|bits| bits.sum()).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_bits_or(f: impl Fn(u64) -> Result<CallBits, String>) -> Result<u64, String> {
    (0..4).map(f).map(|bits| bits.map(|bits| bits.bits)).sum()
}

/// The list is changed in parts.
#[cfg_attr(blood, blood::visible)]
pub fn handed_chunks(list: &mut [u64], size: usize, mut f: impl FnMut(&mut [u64])) {
    list.chunks_mut(size).for_each(|chunk| f(chunk));
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_values<T>(list: Vec<T>, f: impl FnOnce(&mut [T])) -> Vec<T> {
    let mut list = list;
    f(&mut list);
    list
}

/// The closure changes each text where it is.
#[cfg_attr(blood, blood::visible)]
pub fn handed_texts(text: &str, mut f: impl FnMut(&mut String)) -> Vec<String> {
    let mut all: Vec<String> = text.split(' ').map(String::from).collect();
    all.iter_mut().for_each(|text| f(text));
    all
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_numbers(mut f: impl FnMut(&mut Vec<u32>, &mut Vec<usize>)) -> Vec<u32> {
    let (mut list, mut lengths) = (vec![1, 2], Vec::new());
    (0..3).for_each(|_| f(&mut list, &mut lengths));
    list.extend(lengths.into_iter().map(|n| n as u32));
    list
}

/// Data of any size, until the closure fails. What it changed before that stays.
#[cfg_attr(blood, blood::visible)]
pub fn handed_lists(
    mut all: Vec<Vec<String>>,
    mut f: impl FnMut(&mut Vec<Vec<String>>, &mut Option<Box<CallNamed>>) -> Result<(), String>,
) -> (Vec<Vec<String>>, Option<Box<CallNamed>>, Option<String>) {
    let mut named = None;
    for _ in 0..5 {
        if let Err(why) = f(&mut all, &mut named) {
            return (all, named, Some(why));
        }
    }
    (all, named, None)
}

/// One that Rust keeps.
#[cfg_attr(blood, blood::visible)]
pub fn handed_kept(mut f: Box<dyn FnMut(&mut Vec<Vec<String>>) + Send>) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    (0..3).for_each(|_| f(&mut all));
    all
}

#[cfg_attr(blood, blood::visible)]
pub struct CallNamed {
    pub id: u32,
    pub name: String,
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_named(mut named: CallNamed, mut f: impl FnMut(&mut CallNamed)) -> CallNamed {
    f(&mut named);
    f(&mut named);
    named
}

/// An object next to a number, and two at once.
#[cfg_attr(blood, blood::visible)]
pub fn handed_pairs(n: u64, mut f: impl FnMut((u64, Item)), mut g: impl FnMut((Item, String, Item))) {
    (0..n).for_each(|i| f((i, Item::new(i * 10, "one"))));
    g((Item::new(1, "first"), "between".into(), Item::new(2, "second")));
}

/// An array of objects is a tuple for Blood.
#[cfg_attr(blood, blood::visible)]
pub fn handed_both(mut f: impl FnMut([Item; 2]) -> u64) -> u64 {
    f([Item::new(1, "left"), Item::new(2, "right")])
}

/// The object may not be there.
#[cfg_attr(blood, blood::visible)]
pub fn handed_maybe(mut f: impl FnMut((u64, Option<Item>)) -> Option<Item>) -> u64 {
    let kept = [f((1, None)), f((2, Some(Item::new(7, "x"))))];
    kept.iter().flatten().map(Item::id).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_cow(text: &str, f: impl Fn(&str) -> Cow<'_, str>) -> String {
    text.split(' ').map(f).collect::<Vec<_>>().join(" ")
}

#[cfg_attr(blood, blood::visible)]
pub fn handed_cow_list(f: impl Fn(&[u32]) -> Result<Cow<'_, [u32]>, String>) -> Result<Vec<u32>, String> {
    f(&[1, 2, 3]).map(Cow::into_owned)
}

/// The argument has the lifetime of the text, and the longest of them is what comes back.
#[cfg_attr(blood, blood::visible)]
pub fn handed_named_lifetime<'a>(text: &'a str, f: impl FnMut(&&'a str) -> u64, mut g: impl FnMut(&'a str)) -> &'a str {
    let longest = text.split(' ').max_by_key(f).unwrap_or(text);
    g(longest);
    longest
}
