//! What Rust keeps for as long as the program runs: `&'static` parameters, and a trait that holds for `'static` alone.

use std::fmt;
use std::sync::Mutex;

static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Adds a name, and says which one it is.
#[cfg_attr(blood, blood::visible)]
pub fn add_name(name: &'static str) -> usize {
    let mut names = NAMES.lock().unwrap();
    names.push(name);
    names.len() - 1
}

#[cfg_attr(blood, blood::visible)]
pub fn name_of(number: usize) -> Option<&'static str> {
    NAMES.lock().unwrap().get(number).copied()
}

/// Whether both are at the same place.
#[cfg_attr(blood, blood::visible)]
pub fn is_same_name(one: usize, other: usize) -> bool {
    let names = NAMES.lock().unwrap();
    std::ptr::eq(names[one], names[other])
}

/// A kind of value with a name from the source, as for a metric or a field.
#[cfg_attr(blood, blood::visible)]
pub struct Metric {
    name: &'static str,
    unit: Option<&'static str>,
    bounds: &'static [f64],
}

impl Metric {
    pub fn new(name: &'static str, unit: Option<&'static str>, bounds: &'static [f64]) -> Self {
        Metric { name, unit, bounds }
    }
    pub fn name(&self) -> &'static str {
        self.name
    }
    pub fn unit(&self) -> Option<&'static str> {
        self.unit
    }
    pub fn bounds(&self) -> &'static [f64] {
        self.bounds
    }
}

/// The result borrows from `text` alone, though it can be `other`.
#[cfg_attr(blood, blood::visible)]
pub fn text_or_name<'a>(text: &'a str, other: &'static str) -> &'a str {
    if text.is_empty() { other } else { text }
}

#[cfg_attr(blood, blood::visible)]
pub async fn name_later(name: &'static str) -> &'static str {
    std::future::ready(name).await
}

/// A part of a text, which only says what it is where that stays.
pub struct Label<'a>(&'a str);

impl Label<'static> {
    pub fn new(text: &'static str) -> Self {
        Label(text)
    }
}

impl fmt::Display for Label<'static> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}>", self.0)
    }
}

/// A trait of the crate's own that only such a label has.
pub trait Stays {
    fn stays(&self) -> &'static str;
}

impl Stays for Label<'static> {
    fn stays(&self) -> &'static str {
        self.0
    }
}

/// The instance for which it all holds.
#[cfg_attr(blood, blood::expose(traits = [Stays]))]
pub type FixedLabel = Label<'static>;
