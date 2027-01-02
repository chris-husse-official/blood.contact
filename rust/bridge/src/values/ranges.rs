//! `Range<T>` is a tuple of where it starts and where it ends.

use std::ops::{Range, RangeInclusive};

super::everywhere! { Range<usize>: range range_maybe range_pair range_all range_lent range_asked range_kept range_awaited RangeHolder range_held range_changed }

super::everywhere! { RangeInclusive<u64>: whole whole_maybe whole_pair whole_all whole_lent whole_asked whole_kept whole_awaited WholeHolder whole_held whole_changed }

/// Its parts are behind methods, so it is made and taken apart in another way than a `Range`.
#[cfg_attr(blood, blood::visible)]
pub fn whole_of_values<T>(x: RangeInclusive<T>, n: RangeInclusive<u32>) -> (RangeInclusive<T>, u32) {
    let sum = n.sum();
    let (start, end) = x.into_inner();
    (end..=start, sum)
}

#[cfg_attr(blood, blood::visible)]
pub fn whole_of_texts(x: RangeInclusive<String>, ask: impl Fn(&RangeInclusive<u8>) -> bool) -> Option<RangeInclusive<String>> {
    ask(&(1..=2)).then_some(x)
}

#[cfg_attr(blood, blood::visible)]
pub struct WholeKept {
    range: RangeInclusive<u32>,
}

impl WholeKept {
    pub fn new(range: RangeInclusive<u32>) -> WholeKept {
        WholeKept { range }
    }

    pub fn range(&self) -> &RangeInclusive<u32> {
        &self.range
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn range_of_others(a: Range<i32>, b: Range<char>, c: Range<f64>) -> (Range<i32>, Range<char>, Range<f64>) {
    (a, b, c)
}

#[cfg_attr(blood, blood::visible)]
pub fn range_of_texts(a: Range<String>) -> Range<String> {
    a.end..a.start
}

/// Of values of Blood's, each of which is moved.
#[cfg_attr(blood, blood::visible)]
pub fn range_of_values<T>(x: Range<T>, all: Vec<Range<T>>) -> (Range<T>, Vec<Range<T>>) {
    (x.end..x.start, all)
}

#[cfg_attr(blood, blood::visible)]
pub fn range_of_values_asked<T>(x: Range<T>, ask: impl FnOnce(Range<T>) -> Option<Range<T>>) -> Option<Range<T>> {
    ask(x)
}

/// A name of the crate's own makes it that.
#[cfg_attr(blood, blood::expose)]
pub type Span = Range<u8>;

#[cfg_attr(blood, blood::visible)]
pub fn range_named(x: Span) -> Span {
    x
}
