//! Lists of tuples and of other things that have values of Blood's in them.

use std::collections::HashMap;
use std::hash::Hash;

/// Also looked into by what is only like a key: see `generics/likes.rs`.
#[cfg_attr(blood, blood::expose(methods = [new, insert, len], with = [
    get(Q = _), get(Q = like), contains_key(Q = _), contains_key(Q = like), remove(Q = _), remove(Q = like),
]))]
pub type FormTable<K: Hash + Eq, V> = HashMap<K, V>;

#[cfg_attr(blood, blood::visible)]
pub fn table<K: Hash + Eq, V>(pairs: Vec<(K, V)>) -> FormTable<K, V> {
    pairs.into_iter().collect()
}

/// By the trait's own name for it.
#[cfg_attr(blood, blood::visible)]
pub fn add_all<K: Hash + Eq, V>(table: &mut FormTable<K, V>, pairs: impl IntoIterator<Item = (K, V)>) {
    table.extend(pairs);
}

/// How often each comes, in the order in which they come first.
#[cfg_attr(blood, blood::visible)]
pub fn counted<T: PartialEq>(list: Vec<T>) -> Vec<(T, u32)> {
    let mut all: Vec<(T, u32)> = Vec::new();
    for x in list {
        match all.iter_mut().find(|(y, _)| *y == x) {
            Some((_, n)) => *n += 1,
            None => all.push((x, 1)),
        }
    }
    all
}

/// Lists in rows, and what may be missing.
#[cfg_attr(blood, blood::visible)]
pub fn grouped<K: PartialEq, V>(pairs: Vec<(Option<K>, V)>) -> Vec<(Option<K>, Vec<V>)> {
    let mut all: Vec<(Option<K>, Vec<V>)> = Vec::new();
    for (k, v) in pairs {
        match all.iter_mut().find(|(l, _)| *l == k) {
            Some((_, list)) => list.push(v),
            None => all.push((k, vec![v])),
        }
    }
    all
}

#[cfg_attr(blood, blood::visible)]
pub fn rows<T>(rows: Vec<Vec<T>>) -> Vec<Vec<T>> {
    rows.into_iter().rev().collect()
}

/// Through a closure, both ways, in an error, and where there may be none.
#[cfg_attr(blood, blood::visible)]
pub fn mapped<A, B>(list: Vec<(A, u8)>, f: impl FnOnce(Vec<(A, u8)>) -> Vec<(u8, B)>) -> Option<Vec<(u8, B)>> {
    if list.is_empty() { None } else { Some(f(list)) }
}

#[cfg_attr(blood, blood::visible)]
pub fn refused<T>(list: Option<Vec<[T; 2]>>) -> Result<(), Vec<[T; 2]>> {
    list.map_or(Ok(()), Err)
}

/// Texts and lists of its own next to values of Blood's, in a row, alone, and as what a closure gives.
#[cfg_attr(blood, blood::visible)]
pub fn labelled<T>(rows: Vec<(String, T, Vec<usize>)>) -> Vec<(T, String)> {
    rows.into_iter().map(|(label, x, all)| (x, format!("{label} {all:?}"))).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn one_labelled<T>(row: (String, T), other: Option<(T, Vec<u8>)>, f: impl FnOnce(u8) -> (String, T)) -> (String, Vec<T>) {
    let (mut text, x) = row;
    let mut all = vec![x];
    if let Some((x, bytes)) = other {
        text += &format!(" {bytes:?}");
        all.push(x);
    }
    let (more, x) = f(7);
    all.push(x);
    (text + &more, all)
}

/// Lends its values to be changed: all, two halves, some or none.
pub struct Line<T>(Vec<T>);

#[cfg_attr(blood, blood::expose)]
pub type LineOf<T> = Line<T>;

impl<T> Line<T> {
    pub fn of(all: Vec<T>) -> Line<T> {
        Line(all)
    }

    pub fn all(&self) -> &[T] {
        &self.0
    }

    pub fn all_mut(&mut self) -> &mut [T] {
        &mut self.0
    }

    pub fn halves_mut(&mut self, at: usize) -> (&mut [T], &mut [T]) {
        self.0.split_at_mut(at)
    }

    pub fn from_mut(&mut self, at: usize) -> Option<&mut [T]> {
        self.0.get_mut(at..)
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
#[cfg_attr(blood, blood::visible)]
pub struct Dot {
    pub x: u8,
    pub y: u32,
}

/// The same of what both languages have as themselves.
#[cfg_attr(blood, blood::visible)]
pub struct Plot(Vec<u16>, Vec<Dot>);

impl Plot {
    pub fn new() -> Plot {
        Plot(vec![1, 2, 3, 4, 5], vec![Dot { x: 1, y: 2 }, Dot { x: 3, y: 4 }])
    }

    pub fn heights(&self) -> &[u16] {
        &self.0
    }

    pub fn heights_mut(&mut self) -> &mut [u16] {
        &mut self.0
    }

    pub fn dots(&self) -> &[Dot] {
        &self.1
    }

    pub fn dots_mut(&mut self) -> &mut [Dot] {
        &mut self.1
    }
}
