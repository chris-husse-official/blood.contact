//! Closures that Rust gives.

use crate::calls::{Bag, Item, Refused};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[cfg_attr(blood, blood::expose)]
pub type Rule = Box<dyn Fn(u64) -> u64 + Send + Sync>;

#[cfg_attr(blood, blood::expose)]
pub type LocalRule = Box<dyn Fn(u64) -> u64>;

#[cfg_attr(blood, blood::expose)]
pub type Counter = Box<dyn FnMut() -> u64 + Send>;

/// Runs once, and then it is gone.
#[cfg_attr(blood, blood::expose)]
pub type Finish = Box<dyn FnOnce(&str) -> Result<Item, Refused> + Send>;

#[cfg_attr(blood, blood::expose)]
pub type Test<'t> = Box<dyn Fn(&str) -> bool + 't>;

/// Gives what it borrows itself.
#[cfg_attr(blood, blood::expose)]
pub type Find<'b> = Box<dyn Fn(u64) -> Option<&'b Item> + 'b>;

/// Gives a part of what it gets.
#[cfg_attr(blood, blood::expose)]
pub type Cut = Box<dyn Fn(&str) -> &str + Send + Sync>;

#[cfg_attr(blood, blood::expose)]
pub type Change = Box<dyn FnMut(&mut Item, u8, Option<String>) + Send>;

#[cfg_attr(blood, blood::expose)]
pub type CallWords<'t> = Box<dyn Iterator<Item = &'t str> + 't>;

/// The name that the result of `countdown` has in Blood.
#[cfg_attr(blood, blood::expose)]
pub type Counting = Box<dyn Iterator<Item = u64>>;

#[cfg_attr(blood, blood::visible)]
pub fn adder(n: u64) -> impl Fn(u64) -> u64 {
    move |x| x + n
}

/// Not for other threads.
#[cfg_attr(blood, blood::visible)]
pub fn local_adder(n: u64) -> impl Fn(u64) -> u64 {
    let n = std::rc::Rc::new(n);
    move |x| x + *n
}

#[cfg_attr(blood, blood::visible)]
pub fn rule(name: &str) -> Option<Rule> {
    match name {
        "double" => Some(Box::new(|x| x * 2)),
        "half" => Some(Box::new(|x| x / 2)),
        _ => None,
    }
}

/// The result calls Blood's closure twice.
#[cfg_attr(blood, blood::visible)]
pub fn twice(f: impl Fn(u64) -> u64 + Send + Sync + 'static) -> impl Fn(u64) -> u64 {
    move |x| f(f(x))
}

/// Panics in the call.
#[cfg_attr(blood, blood::visible)]
pub fn below(limit: u64) -> Result<impl Fn(u64) -> u64, Refused> {
    let checked = move |x| {
        assert!(x < limit, "{x} is not below {limit}");
        x
    };
    if limit == 0 { Err(Refused { at: limit }) } else { Ok(checked) }
}

#[cfg_attr(blood, blood::visible)]
pub fn counter(mut n: u64) -> impl FnMut() -> u64 {
    move || {
        n += 1;
        n
    }
}

/// The closure holds the item until it gives it.
#[cfg_attr(blood, blood::visible)]
pub fn renamer(mut item: Item) -> impl FnOnce(&str) -> Result<Item, Refused> {
    move |name| {
        if name.is_empty() {
            return Err(Refused { at: item.id() });
        }
        item.rename(name);
        Ok(item)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn longer_than(text: &str) -> impl Fn(&str) -> bool {
    move |other| other.len() > text.len()
}

#[cfg_attr(blood, blood::visible)]
pub fn finder<'b>(bag: &'b Bag) -> impl Fn(u64) -> Option<&'b Item> {
    |id| bag.items.iter().find(|item| item.id == id)
}

#[cfg_attr(blood, blood::visible)]
pub fn cutter(at: char) -> impl Fn(&str) -> &str {
    move |text| text.split(at).next().unwrap_or(text)
}

#[cfg_attr(blood, blood::visible)]
pub fn changer() -> impl FnMut(&mut Item, u8, Option<String>) {
    let mut changes = 0;
    move |item, n, name| {
        changes += u64::from(n);
        item.id += changes;
        item.name = name.unwrap_or_default();
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn call_words(text: &str, longer: usize) -> impl Iterator<Item = &str> {
    text.split_whitespace().filter(move |word| word.len() > longer)
}

static COUNTDOWNS: AtomicUsize = AtomicUsize::new(0);

struct Countdown(u64);

impl Iterator for Countdown {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        self.0 = self.0.checked_sub(1)?;
        Some(self.0 + 1)
    }
}

impl Drop for Countdown {
    fn drop(&mut self) {
        COUNTDOWNS.fetch_sub(1, Relaxed);
    }
}

/// 3, 2, 1.
#[cfg_attr(blood, blood::visible)]
// site: countdown
pub fn countdown() -> impl Iterator<Item = u64> { // site-part: result "impl Iterator<Item = u64>"
    COUNTDOWNS.fetch_add(1, Relaxed);
    Countdown(3)
}
// site: end

/// How many countdowns have not been dropped yet.
#[cfg_attr(blood, blood::visible)]
pub fn open_countdowns() -> usize {
    COUNTDOWNS.load(Relaxed)
}
