//! A slice of values for which Blood has other bytes is a list of copies.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::net::IpAddr;
use std::num::NonZero;
use std::ops::Range;
use std::time::Duration;

#[cfg_attr(blood, blood::visible)]
pub struct LentLists {
    spans: Vec<Range<usize>>,
    times: Vec<Duration>,
    wide: Vec<u128>,
    maybe: Vec<Option<char>>,
}

impl LentLists {
    pub fn new(count: u32) -> LentLists {
        LentLists {
            spans: (0..count as usize).map(|n| n..n * n).collect(),
            times: (0..count).map(|n| Duration::from_millis(n.into())).collect(),
            wide: (0..count).map(|n| u128::MAX - u128::from(n)).collect(),
            maybe: (0..count).map(|n| (n % 2 == 1).then_some('\u{e9}')).collect(),
        }
    }

    pub fn spans(&self) -> &[Range<usize>] {
        &self.spans
    }

    /// What is given borrows nothing, so the list can change next to it.
    pub fn clear(&mut self) {
        self.spans.clear();
    }

    pub fn times(&self, least: usize) -> Option<&[Duration]> {
        (self.times.len() >= least).then_some(&self.times)
    }

    pub fn wide(&self, from: usize) -> Result<&[u128], String> {
        self.wide.get(from..).ok_or_else(|| format!("{from} is too far"))
    }

    pub fn maybe(&self) -> (&[Option<char>], usize) {
        (&self.maybe, self.maybe.len())
    }

    pub fn halves(&self) -> Vec<&[Duration]> {
        self.times.chunks(2).collect()
    }

    pub fn each(&self, mut seen: impl FnMut(&[Range<usize>], &[u128]) -> u32) -> u32 {
        seen(&self.spans, &self.wide) + seen(&[], &self.wide[1..])
    }
}

/// From what Blood has lent: still a copy.
#[cfg_attr(blood, blood::visible)]
pub fn lent_back<'a>(all: &'a [NonZero<u32>], addresses: &'a [IpAddr]) -> (&'a [NonZero<u32>], &'a [IpAddr]) {
    (&all[1..], addresses)
}

#[cfg_attr(blood, blood::visible)]
pub async fn lent_awaited(lists: &LentLists) -> &[Range<usize>] {
    lists.spans()
}

/// A `Cow` borrows from the copies that the call has.
#[cfg_attr(blood, blood::visible)]
pub fn lent_cows(all: &[String]) -> Vec<Cow<'_, str>> {
    all.iter().map(|text| if text.contains(' ') { text.replace(' ', "_").into() } else { text.into() }).collect()
}

/// An array of what is lent is a tuple, and each part a copy.
#[cfg_attr(blood, blood::visible)]
pub fn lent_ends(all: &[OsString]) -> Option<[&OsStr; 2]> {
    Some([all.first()?, all.last()?])
}

#[cfg_attr(blood, blood::visible)]
pub fn lent_halves(lists: &LentLists) -> [(&[Range<usize>], usize); 2] {
    let (left, right) = lists.spans().split_at(lists.spans.len() / 2);
    [(left, left.len()), (right, right.len())]
}
