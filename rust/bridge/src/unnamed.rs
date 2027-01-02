//! What functions give that has no name in the crate: an `impl Trait`, an iterator of the standard library, a pointer to a
//! function. Blood makes a name up, inside of the type or of the service.

use crate::calls::{Bag, Item, Refused};
use std::collections::BTreeMap;
use std::fmt::Display;
pub use std::iter::Iterator;

// ---- of functions: `Rust.Given..`

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_adder(n: u32) -> impl Fn(u32) -> u32 {
    move |x| x + n
}

/// The same type, which is called after the first.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_times(n: u32) -> impl Fn(u32) -> u32 {
    move |x| x * n
}

/// Not for other threads.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_local(n: u32) -> impl Fn(u32) -> u32 {
    let n = std::rc::Rc::new(n);
    move |x| x + *n
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_counter(mut n: u32) -> Option<impl FnMut() -> u32> {
    (n > 0).then_some(move || {
        n += 1;
        n
    })
}

/// Holds the item until it gives it, once.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_holder(item: Item) -> impl FnOnce(u32) -> Result<Item, Refused> {
    move |n| if n == 0 { Err(Refused { at: item.id() }) } else { Ok(item) }
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_pointer(double: bool) -> fn(u32) -> u32 {
    if double { |x| 2 * x } else { |x| x }
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_first(of_all: bool) -> Option<fn(&str) -> &str> {
    of_all.then_some(|text| &text[..1])
}

/// Something with a text, of which nobody says more.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_shown(n: u32) -> impl Display {
    format!("<{n}>")
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_numbers(n: u32) -> Result<impl Iterator<Item = u32>, Refused> {
    if n == 0 { Err(Refused { at: 0 }) } else { Ok((0..n).map(|x| x * x)) }
}

/// Borrows two texts for as long as each of them says itself.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_words(a: &str, b: &str) -> impl Iterator<Item = String> {
    a.split(' ').zip(b.split(' ')).map(|(a, b)| format!("{a}{b}"))
}

/// What it gives is as long as the shorter one.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_both<'t, 'b>(text: &'t str, bag: &'b Bag) -> impl Iterator<Item = (&'t str, &'b Item)> {
    text.split(' ').zip(bag.iter())
}

/// Two in a tuple, one of which may not be there.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_parts(text: &str, n: u32) -> (impl Iterator<Item = char>, Option<impl Fn(u32) -> u32>, usize) {
    (text.chars().rev(), (n > 0).then_some(move |x| x * n), text.len())
}

/// What a future gives.
#[cfg_attr(blood, blood::visible)]
pub async fn unnamed_later(n: u32) -> Result<impl Iterator<Item = u32>, Refused> {
    std::future::ready(()).await;
    if n == 0 { Err(Refused { at: 0 }) } else { Ok((0..n).map(|x| x + 1)) }
}

#[cfg_attr(blood, blood::visible)]
pub async fn unnamed_lines(text: &str) -> impl Iterator<Item = &str> {
    std::future::ready(()).await;
    text.split('|')
}

/// An iterator of the standard library.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_backwards(list: &[u32]) -> std::iter::Rev<std::slice::Iter<'_, u32>> {
    list.iter().rev()
}

/// Panics in the third step.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_panic() -> impl Iterator<Item = u32> + Clone {
    (0..).inspect(|n| assert!(*n < 2, "no more than two"))
}

/// The adapters themselves, for which their trait is named. What `zip` gets has to be picked, and `map` gives.
#[cfg_attr(blood, blood::expose(traits = [Iterator], methods = [next, rev, take, enumerate, map, zip], with = [zip(U = UnnamedNumbers), map(B = i64)]))]
pub type UnnamedNumbers<'a> = std::slice::Iter<'a, i16>;

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_items(all: &[i16]) -> UnnamedNumbers<'_> {
    all.iter()
}

// ---- that hold a closure of Blood's

/// Nothing says `'static`, but what it gives has the closure for as long as it is there.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_composed(f: impl Fn(u64) -> u64) -> impl Fn(u64) -> u64 {
    move |x| f(f(x))
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_mapped(n: u32, f: impl FnMut(u32) -> u32) -> impl Iterator<Item = u32> {
    (0..n).map(f)
}

/// What has the closure says so with a lifetime.
#[cfg_attr(blood, blood::visible)]
pub struct UnnamedHeld<'a>(Box<dyn Fn(&str) -> bool + 'a>);

impl<'a> UnnamedHeld<'a> {
    pub fn holds(&self, text: &str) -> bool {
        (self.0)(text)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_held<'a>(rule: impl Fn(&str) -> bool + 'a) -> UnnamedHeld<'a> {
    UnnamedHeld(Box::new(rule))
}

/// The text has the lifetime, too.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_held_with<'a>(start: &'a str, rule: impl Fn(&str) -> bool + 'a) -> UnnamedHeld<'a> {
    UnnamedHeld(Box::new(move |text| text.starts_with(start) && rule(text)))
}

// ---- of an object

impl Bag {
    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.slice().iter()
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.slice().iter().map(Item::name)
    }
    /// To change each.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        self.slice_mut().iter_mut()
    }
    pub fn into_items(self) -> impl Iterator<Item = Item> {
        self.into_vec().into_iter()
    }
}

// ---- of a container of values of Blood

pub struct Bin<K, V>(BTreeMap<K, V>);

#[cfg_attr(blood, blood::expose)]
pub type UnnamedBin<K: Ord, V> = Bin<K, V>;

impl<K: Ord, V> Bin<K, V> {
    pub fn new() -> Self {
        Bin(BTreeMap::new())
    }
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.0.insert(key, value)
    }
    pub fn get(&self, key: &K) -> Option<&V> {
        self.0.get(key)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.0.iter()
    }
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.0.keys()
    }
    /// A type of the standard library with both parameters.
    pub fn backwards(&self) -> std::iter::Rev<std::collections::btree_map::Iter<'_, K, V>> {
        self.0.iter().rev()
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.0.values_mut()
    }
    /// Compares keys whenever it is called.
    pub fn finder<'a>(&'a self) -> impl Fn(&K) -> Option<&'a V> {
        |key| self.0.get(key)
    }
    pub fn into_all(self) -> impl Iterator<Item = (K, V)> {
        self.0.into_iter()
    }
    /// It owns the values as well, of which its type says nothing.
    pub fn into_keys(self) -> impl Iterator<Item = K> {
        self.0.into_keys()
    }
}

/// Each value twice.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_twice<T: Clone>(list: Vec<T>) -> impl Iterator<Item = T> {
    list.into_iter().flat_map(|x| [x.clone(), x])
}

/// Compares what it gets.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_larger<T: Ord>() -> impl Fn(T, T) -> T {
    |a, b| a.max(b)
}

/// Holds a value and gives it for another one.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_swap<T>(mut value: T) -> impl FnMut(T) -> T {
    move |new| std::mem::replace(&mut value, new)
}

/// A closure that borrows, of a type for which the crate has a name that does not.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_rule(list: &[u64]) -> impl Fn(u64) -> u64 {
    |i| list[i as usize]
}

/// Says how long the list is that it has, whatever is in there.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_length<T>(list: Vec<T>) -> impl Fn(u64) -> u64 {
    move |more| list.len() as u64 + more
}

/// An iterator of the standard library with a type parameter.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_split(path: &str) -> Option<std::str::Split<'_, char>> {
    path.contains('/').then(|| path.split('/'))
}

/// A list of objects that are given away.
#[cfg_attr(blood, blood::visible)]
pub fn unnamed_total<I: IntoIterator<Item = UnnamedRow>>(rows: I) -> usize {
    rows.into_iter().map(|row| row.0.len()).sum()
}

#[cfg_attr(blood, blood::visible)]
pub struct UnnamedRow(Vec<u8>);

impl UnnamedRow {
    pub fn new(len: u8) -> UnnamedRow {
        UnnamedRow(vec![0; len.into()])
    }
}

/// A place that may be empty, lent to be changed, and a bound that says nothing about lifetimes.
#[cfg_attr(blood, blood::visible)]
pub struct UnnamedChoice<'a>(&'a str, Option<usize>);

#[cfg_attr(blood, blood::visible)]
pub fn unnamed_choice(of: &str) -> UnnamedChoice<'_> {
    UnnamedChoice(of, None)
}

impl UnnamedChoice<'_> {
    pub fn selected_mut(&mut self) -> &mut Option<usize> {
        &mut self.1
    }

    pub fn count(self) -> usize
    where
        Self: Sized,
    {
        self.0.len() + self.1.unwrap_or(100)
    }
}
