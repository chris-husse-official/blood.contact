//! Structs that are objects for one part of them, and have public fields: Blood reads and changes these.

use std::sync::atomic::{AtomicI64, Ordering};

/// How many parts there are.
static PARTS: AtomicI64 = AtomicI64::new(0);

#[cfg_attr(blood, blood::visible)]
pub fn live_parts() -> i64 {
    PARTS.load(Ordering::SeqCst)
}

/// Nobody sees into it.
#[cfg_attr(blood, blood::visible)]
pub struct FieldPart {
    number: u32,
}

impl FieldPart {
    pub fn new(number: u32) -> Self {
        PARTS.fetch_add(1, Ordering::SeqCst);
        FieldPart { number }
    }
    pub fn number(&self) -> u32 {
        self.number
    }
    pub fn grow(&mut self) {
        self.number += 1;
    }
}

impl Drop for FieldPart {
    fn drop(&mut self) {
        PARTS.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible)]
pub struct FieldNote {
    pub text: String,
    pub pages: Vec<u32>,
}

/// All of it is public, but for what is in one field.
#[cfg_attr(blood, blood::visible)]
pub struct FieldOptions {
    pub append: bool,
    pub name: String,
    pub part: FieldPart,
    pub spare: Option<FieldPart>,
    pub title: Option<String>,
    pub sizes: Vec<u64>,
    pub r#type: (u8, char),
}

impl FieldOptions {
    pub fn said(&self) -> String {
        let spare = self.spare.as_ref().map_or(0, |part| part.number);
        format!("{} {} {} {spare} {:?} {:?} {:?}", self.append, self.name, self.part.number, self.title, self.sizes, self.r#type)
    }
}

/// Has a field that is not public, so only the crate makes one.
#[cfg_attr(blood, blood::visible)]
#[derive(Hash)]
pub struct FieldHalf {
    pub level: u8,
    /// Has the name of what `Hash` gives.
    pub hash: u32,
    secret: u32,
}

impl FieldHalf {
    pub fn start(level: u8) -> Self {
        FieldHalf { level, hash: 7, secret: 1 }
    }
    /// Has the name that would be made for a field.
    pub fn set_level(&mut self, level: u8) {
        self.level = level;
        self.secret += 1;
    }
    pub fn secret(&self) -> u32 {
        self.secret
    }
}

/// A crate may add fields to it.
#[cfg_attr(blood, blood::visible)]
#[non_exhaustive]
#[derive(Default)]
pub struct FieldMore {
    pub width: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible)]
pub struct FieldTurn {
    by: f32,
}

impl FieldTurn {
    pub fn of(by: f32) -> Self {
        FieldTurn { by }
    }
    pub fn by(&self) -> f32 {
        self.by
    }
}

/// `Copy`, and one part is hidden.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible)]
pub struct FieldPlace {
    pub at: (f32, f32),
    pub turn: FieldTurn,
}

impl FieldPlace {
    pub fn said(&self) -> String {
        format!("{:?} {}", self.at, self.turn.by)
    }
}

/// With a value of Blood's.
pub struct Labelled<T> {
    pub label: String,
    pub value: T,
    pub others: Vec<T>,
    pub last: Option<T>,
    seen: u32,
}

#[cfg_attr(blood, blood::expose)]
pub type FieldLabelled<T: PartialEq> = Labelled<T>;

impl<T> Labelled<T> {
    pub fn start(value: T) -> Self {
        Labelled { label: String::new(), value, others: Vec::new(), last: None, seen: 0 }
    }
    pub fn seen(&self) -> u32 {
        self.seen
    }
}

impl<T: PartialEq> Labelled<T> {
    pub fn is_last(&self) -> bool {
        self.last.as_ref() == Some(&self.value)
    }
}

/// Borrows, and has an object.
#[cfg_attr(blood, blood::visible)]
pub struct FieldView<'a> {
    pub text: &'a str,
    pub part: FieldPart,
}
