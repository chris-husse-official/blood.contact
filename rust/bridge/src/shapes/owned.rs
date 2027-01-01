//! Text and lists that a result owns, and errors that cross as their text.

use super::Token;
use std::error::Error;
use std::fmt;

#[cfg_attr(blood, blood::visible)]
pub fn echo(text: &str) -> String {
    text.to_string()
}

/// `0, 1, ..`, in a buffer with room for `room` more.
#[cfg_attr(blood, blood::visible)]
pub fn count(len: u32, room: u32) -> Vec<u32> {
    let mut list = Vec::with_capacity((len + room) as usize);
    list.extend(0..len);
    list
}

/// The elements have 64 bits in Blood, whatever they have here.
#[cfg_attr(blood, blood::visible)]
pub fn places(text: &str, sought: u8) -> Vec<usize> {
    text.bytes().enumerate().filter(|(_, b)| *b == sought).map(|(i, _)| i).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn negated(xs: &[i64]) -> Vec<isize> {
    xs.iter().map(|x| -*x as isize).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn positive(xs: &[f64]) -> Option<Vec<bool>> {
    (!xs.is_empty()).then(|| xs.iter().map(|x| *x > 0.0).collect())
}

#[cfg_attr(blood, blood::visible)]
pub struct Report {
    pub text: String,
    pub note: Option<String>,
    pub sizes: Vec<u64>,
    pub words: u32,
}

#[cfg_attr(blood, blood::visible)]
pub enum Rejected {
    Empty,
    Word { at: u64, text: String },
}

/// Refuses an empty text and the word "bad".
#[cfg_attr(blood, blood::visible)]
pub fn report(text: &str) -> Result<Report, Rejected> {
    let words: Vec<&str> = text.split(' ').collect();
    if text.is_empty() {
        return Err(Rejected::Empty);
    }
    if let Some(at) = words.iter().position(|w| *w == "bad") {
        return Err(Rejected::Word { at: at as u64, text: words[at].to_string() });
    }
    Ok(Report {
        text: text.to_uppercase(),
        note: (words.len() > 1).then(|| words[1].to_string()),
        sizes: words.iter().map(|w| w.len() as u64).collect(),
        words: words.len() as u32,
    })
}

/// Not marked and not plain, so only its text crosses. What it does when it is printed and dropped depends
/// on the text.
pub struct Fault(String);

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "fault: {}", self.0)?;
        assert!(self.0 != "panics", "asked to panic");
        if self.0 == "fails" { Err(fmt::Error) } else { Ok(()) }
    }
}

impl Drop for Fault {
    fn drop(&mut self) {
        assert!(self.0 != "panics when dropped", "asked to panic");
    }
}

/// An object, or a fault with this text.
#[cfg_attr(blood, blood::visible)]
pub fn token_or_fault(fault: &str) -> Result<Option<Token>, Fault> {
    if fault.is_empty() { Ok(Some(Token::new(1, "fine"))) } else { Err(Fault(fault.to_string())) }
}

#[derive(Debug)]
pub struct Unprintable {
    #[allow(dead_code)] // `Debug` prints it
    code: u8,
}

#[cfg_attr(blood, blood::visible)]
pub fn only_debug(code: u8) -> Result<(), Unprintable> {
    Err(Unprintable { code })
}

#[cfg_attr(blood, blood::visible)]
pub fn text_error(text: &str) -> Result<(), String> {
    Err(text.to_string())
}

/// The text is borrowed, but Blood gets a copy.
#[cfg_attr(blood, blood::visible)]
pub fn borrowed_error(text: &str) -> Result<u8, &str> {
    Err(text)
}

#[cfg_attr(blood, blood::visible)]
pub fn static_error() -> Result<u8, &'static str> {
    Err("static")
}

#[cfg_attr(blood, blood::visible)]
pub fn boxed_error(number: &str) -> Result<i32, Box<dyn Error>> {
    Ok(number.parse::<i32>()?)
}
