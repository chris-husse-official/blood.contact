//! What a mark can say that no other module needs: data by value, and real instances for some numbers.

use std::cell::Cell;
use std::collections::{BTreeMap, BinaryHeap};
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Dot,
    Line(String, Option<u32>),
    Group { name: String, parts: Vec<Shape>, tags: BTreeMap<String, Vec<u8>> },
}

/// Turns the parts around, on every level.
#[cfg_attr(blood, blood::visible)]
pub fn turned(shape: Shape) -> Shape {
    match shape {
        Shape::Group { name, parts, tags } => {
            Shape::Group { name, parts: parts.into_iter().rev().map(turned).collect(), tags }
        }
        other => other,
    }
}

/// The largest value first. `u64` and `i32` are kept as themselves.
#[cfg_attr(blood, blood::expose(exact = [u64, i32], methods = [new, push, pop, len]))]
pub type Heap<T: Ord> = BinaryHeap<T>;

/// How many bytes Rust has for each value.
#[cfg_attr(blood, blood::visible)]
pub fn width<T: Ord>(_: &Heap<T>) -> usize {
    size_of::<T>()
}

#[cfg_attr(blood, blood::expose(data))]
pub use plainlib::Part as Bit;
#[cfg_attr(blood, blood::expose)]
pub use plainlib::texts;
#[cfg_attr(blood, blood::expose)]
pub use plainlib::wrapped;

thread_local! { static IS_ENTERED: Cell<bool> = const { Cell::new(false) } }

/// Runs before every call, and before every drop.
#[cfg_attr(blood, blood::enter)]
pub fn enter() {
    IS_ENTERED.set(true);
}

/// Says whether `enter` has run on this thread since the last one that asked.
#[cfg_attr(blood, blood::visible)]
pub fn has_entered() -> bool {
    IS_ENTERED.take()
}

/// Counts the drops before which `enter` has run.
#[derive(Clone, Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Door(Arc<AtomicU64>);

impl Door {
    pub fn new() -> Door {
        Door::default()
    }
    pub fn count(&self) -> u64 {
        self.0.load(Relaxed)
    }
    pub fn guest(&self) -> Guest {
        // So that only an `enter` of the drop itself counts.
        IS_ENTERED.set(false);
        Guest(self.0.clone())
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Guest(Arc<AtomicU64>);

impl Drop for Guest {
    fn drop(&mut self) {
        self.0.fetch_add(has_entered() as u64, Relaxed);
    }
}

/// An object that comes from a text by `FromStr`, and goes back by `Display`.
#[derive(Debug)]
#[cfg_attr(blood, blood::visible)]
pub struct Percent(u8);

impl FromStr for Percent {
    type Err = String;
    fn from_str(text: &str) -> Result<Percent, String> {
        let number = text.strip_suffix('%').ok_or_else(|| format!("no % in {text:?}"))?;
        number.parse().map(Percent).map_err(|error| error.to_string())
    }
}

impl fmt::Display for Percent {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}%", self.0)
    }
}
