//! Values that borrow: from an object that can be changed through `&`, from a text and from a slice.

use std::cell::{Ref, RefCell};

#[cfg_attr(blood, blood::visible)]
pub struct Board {
    text: RefCell<String>,
}

/// While one of these lives, nobody can write to the board.
#[cfg_attr(blood, blood::visible)]
pub struct Reading<'a>(Ref<'a, String>);

impl Board {
    pub fn new(text: &str) -> Board {
        Board { text: RefCell::new(text.to_string()) }
    }
    pub fn read(&self) -> Reading<'_> {
        Reading(self.text.borrow())
    }
    /// Frees the old text through a shared borrow. Panics if somebody is reading it.
    pub fn write(&self, text: &str) {
        *self.text.borrow_mut() = text.to_string();
    }
}

impl Reading<'_> {
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// Goes through a text that stays where it is.
#[cfg_attr(blood, blood::visible)]
pub struct Words<'a> {
    rest: std::str::SplitWhitespace<'a>,
}

#[cfg_attr(blood, blood::visible)]
pub fn words(text: &str) -> Words<'_> {
    Words { rest: text.split_whitespace() }
}

impl Words<'_> {
    pub fn next(&mut self) -> Option<String> {
        self.rest.next().map(String::from)
    }
}

/// A part of a list. What it gives away belongs to the list, not to the part.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Window<'a> {
    items: &'a [i32],
}

#[cfg_attr(blood, blood::visible)]
pub fn window(items: &[i32]) -> Window<'_> {
    Window { items }
}

impl<'a> Window<'a> {
    pub fn tail(&self) -> Window<'a> {
        Window { items: self.items.get(1..).unwrap_or(&[]) }
    }
    pub fn items(self) -> &'a [i32] {
        self.items
    }
}
