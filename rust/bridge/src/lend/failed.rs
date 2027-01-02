//! Errors that borrow: a guard, a part of an argument, and a generic one with a borrow for its parameter.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Named places, and who has one.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Seats {
    taken: Vec<(String, String)>,
    given_up: AtomicUsize,
}

/// The right to take the seat `name`, which the one who asks gets if it is free.
#[cfg_attr(blood, blood::visible)]
pub struct FreeSeat<'a> {
    seats: &'a mut Seats,
    name: String,
    is_taken: bool,
}

/// The one who has a seat.
#[cfg_attr(blood, blood::visible)]
pub struct Sitter<'a>(&'a str);

impl Seats {
    pub fn new() -> Self {
        Self::default()
    }
    fn place(&self, name: &str) -> Option<usize> {
        self.taken.iter().position(|(seat, _)| seat == name)
    }
    /// Who has the seat, or the right to take it.
    pub fn who_or_free(&mut self, name: &str) -> Result<&str, FreeSeat<'_>> {
        match self.place(name) {
            Some(place) => Ok(&self.taken[place].1),
            None => Err(FreeSeat { name: name.into(), seats: self, is_taken: false }),
        }
    }
    /// The same where both are objects.
    pub fn sitter_or_free(&mut self, name: &str) -> Result<Sitter<'_>, FreeSeat<'_>> {
        self.who_or_free(name).map(Sitter)
    }
    /// How often nobody took the seat after all.
    pub fn given_up(&self) -> usize {
        self.given_up.load(Relaxed)
    }
}

impl FreeSeat<'_> {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn take(mut self, sitter: &str) {
        self.is_taken = true;
        self.seats.taken.push((self.name.clone(), sitter.into()));
    }
}

impl Drop for FreeSeat<'_> {
    fn drop(&mut self) {
        if !self.is_taken {
            self.seats.given_up.fetch_add(1, Relaxed);
        }
    }
}

impl<'a> Sitter<'a> {
    pub fn name(&self) -> &'a str {
        self.0
    }
}

/// An error of a library that gives back what had no room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoRoom<T> {
    rest: T,
}

impl<T> NoRoom<T> {
    pub fn rest(self) -> T {
        self.rest
    }
}

/// With a text that stays where it is.
#[cfg_attr(blood, blood::expose)]
pub type NoRoomText<'a> = NoRoom<&'a str>;

/// Takes as much as there is room for.
#[cfg_attr(blood, blood::visible)]
pub fn take_some(text: &str, room: usize) -> Result<usize, NoRoom<&str>> {
    if text.len() <= room { Ok(text.len()) } else { Err(NoRoom { rest: &text[room..] }) }
}

/// The word that is no number, with its place, or what they are in all.
#[cfg_attr(blood, blood::visible)]
pub fn sum_words(text: &str) -> Result<u64, (usize, &str)> {
    let mut sum = 0;
    for (i, word) in text.split(' ').enumerate() {
        sum += word.parse::<u64>().map_err(|_| (i, word))?;
    }
    Ok(sum)
}

/// The result borrows from one, the error from the other.
#[cfg_attr(blood, blood::visible)]
pub fn one_or_rest<'a, 'b>(one: &'a str, other: &'b str, is_one: bool) -> Result<Sitter<'a>, NoRoom<&'b str>> {
    if is_one { Ok(Sitter(one)) } else { Err(NoRoom { rest: other }) }
}

/// An `async` one, which Blood waits for.
#[cfg_attr(blood, blood::visible)]
pub async fn take_later(text: &str, room: usize) -> Result<usize, NoRoom<&str>> {
    take_some(text, room)
}

/// Neither a text nor public fields: Blood gets to know which error it is, and that it ended.
pub struct Mute<'a>(&'a AtomicUsize);

impl Drop for Mute<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Relaxed);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn mute(bell: &super::Bell) -> Result<u8, Mute<'_>> {
    Err(Mute(bell.counter()))
}

#[cfg_attr(blood, blood::visible)]
pub fn mute_in_a_box() -> Result<u8, Box<dyn Send>> {
    Err(Box::new(1))
}

/// An error that says what caused it.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub struct BrokenPart {
    what: &'static str,
    cause: Option<Box<BrokenPart>>,
}

impl std::fmt::Display for BrokenPart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is broken", self.what)
    }
}

impl std::error::Error for BrokenPart {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_deref().map(|cause| cause as _)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn broken_part(is_deep: bool) -> Result<u8, BrokenPart> {
    let screw = || BrokenPart { what: "the screw", cause: None };
    let wheel = || BrokenPart { what: "the wheel", cause: Some(Box::new(screw())) };
    Err(if is_deep { BrokenPart { what: "the car", cause: Some(Box::new(wheel())) } } else { screw() })
}

/// The same for one whose data Blood sees.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug, Clone, PartialEq)]
pub enum Unread {
    Number { text: String },
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no number")
    }
}

impl std::error::Error for Unread {}

#[cfg_attr(blood, blood::visible)]
pub fn read_number(text: &str) -> Result<u64, Unread> {
    text.parse().map_err(|_| Unread::Number { text: text.into() })
}

/// It has a text for a lifetime that Blood cannot promise, and what makes that could keep what it borrows.
pub struct Half<'a>(#[allow(dead_code)] &'a str);

impl std::fmt::Display for Half<'static> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("kept")
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn half(text: &str) -> Result<u8, Half<'_>> {
    Err(Half(text))
}
