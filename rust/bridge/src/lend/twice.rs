//! Parameters that are a borrow of a borrow, or of an `Option` of an object.

use crate::dynamic::DynShape;
use crate::waits::Gate;
use std::cell::Cell;

/// How many there are is counted, as each has to be dropped once.
#[cfg_attr(blood, blood::visible)]
pub struct Crate {
    label: String,
    alive: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl Crate {
    pub fn new(label: &str) -> Crate {
        let alive = std::sync::Arc::new(1.into());
        Crate { label: label.into(), alive }
    }

    /// Another one that is counted with this.
    pub fn another(&self, label: &str) -> Crate {
        self.alive.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Crate { label: label.into(), alive: self.alive.clone() }
    }

    pub fn alive(&self) -> u64 {
        self.alive.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Beside a `self`.
    pub fn is_like(&self, other: &Option<Crate>, label: &&str) -> bool {
        self.label == *label && other.as_ref().is_some_and(|other| other.label == self.label)
    }
}

impl Drop for Crate {
    fn drop(&mut self) {
        self.alive.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn twice_of(text: &&str, list: &&[u64], number: &&u32, far: &&&str) -> String {
    format!("{text} {list:?} {number} {far}")
}

/// The text stays where it is, and only the borrow of it ends.
#[cfg_attr(blood, blood::visible)]
pub fn twice_first<'a>(text: &&'a str) -> &'a str {
    text.split(' ').next().unwrap_or_default()
}

#[cfg_attr(blood, blood::visible)]
pub fn twice_objects<'a>(one: &&'a Crate, maybe: &Option<&'a Crate>) -> &'a str {
    maybe.map_or(&one.label, |maybe| &maybe.label)
}

#[cfg_attr(blood, blood::visible)]
pub fn twice_if(text: &Option<&str>) -> usize {
    text.map_or(0, str::len)
}

#[cfg_attr(blood, blood::visible)]
pub fn twice_larger<T: Ord>(a: &&T, b: &&T) -> bool {
    a > b
}

/// A crate inside of an `Option` that is Blood's.
#[cfg_attr(blood, blood::visible)]
pub fn label_if(of: &Option<Crate>) -> String {
    of.as_ref().map_or("none".into(), |of| of.label.clone())
}

#[cfg_attr(blood, blood::visible)]
pub fn label_or_panics(of: &Option<Crate>) -> String {
    of.as_ref().expect("no crate").label.clone()
}

#[cfg_attr(blood, blood::visible)]
pub fn twice_area(of: &&dyn DynShape) -> f64 {
    of.area()
}

#[cfg_attr(blood, blood::visible)]
pub async fn twice_later(gate: &Gate, text: &&str) -> usize {
    gate.pass().await;
    text.len()
}

/// Changes behind a `&`.
#[cfg_attr(blood, blood::visible)]
pub struct Ticker(Cell<u64>);

impl Ticker {
    pub fn new() -> Ticker {
        Ticker(Cell::new(0))
    }

    pub fn tick(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

/// The object itself, so a change is seen.
#[cfg_attr(blood, blood::visible)]
pub fn twice_tick(of: &&Ticker) -> u64 {
    of.tick()
}
