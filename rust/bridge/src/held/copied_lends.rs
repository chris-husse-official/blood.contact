//! What an object that Rust may copy lends of itself: Blood has the bytes of the object, and gets a copy of the part.

use super::copied::HeldKey;

#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Copy)]
#[repr(C)]
pub struct HeldDot {
    pub x: u32,
    pub y: u32,
}

/// A short text with all that it has in itself, as `ArrayString` is one.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct HeldName {
    len: u8,
    text: [u8; 23],
    numbers: [u64; 3],
    dots: [HeldDot; 2],
    keys: [HeldKey; 2],
}

impl HeldName {
    pub fn new(name: &str) -> Self {
        let mut text = [0; 23];
        text[..name.len()].copy_from_slice(name.as_bytes());
        let len = name.len() as u8;
        let n = u32::from(len);
        HeldName {
            len,
            text,
            numbers: [u64::from(len), 1 << 40, 3],
            dots: [HeldDot { x: n, y: 1 }, HeldDot { x: 2, y: n }],
            keys: [HeldKey::new(n), HeldKey::new(n + 1)],
        }
    }
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.text[..self.len.into()]).unwrap()
    }
    pub fn bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
    pub fn numbers(&self) -> &[u64] {
        &self.numbers
    }
    pub fn dots(&self) -> &[HeldDot] {
        &self.dots
    }
    pub fn keys(&self) -> &[HeldKey] {
        &self.keys
    }
    pub fn first(&self) -> Option<&str> {
        self.as_str().get(..1)
    }
    pub fn halves(&self, at: usize) -> (&str, u32, &[u8]) {
        let (one, two) = self.as_str().split_at(at);
        (one, 7, two.as_bytes())
    }
    pub fn checked(&self, least: usize) -> Result<&str, String> {
        if self.bytes().len() < least { Err(format!("{} is too short", self.as_str())) } else { Ok(self.as_str()) }
    }
    /// The longer of the two, of which only one is a `Copy` object.
    pub fn or<'a>(&'a self, other: &'a str) -> &'a str {
        if other.len() > self.bytes().len() { other } else { self.as_str() }
    }
    /// Lends what it has just changed.
    pub fn cut(&mut self, len: u8) -> &str {
        self.len = len;
        self.as_str()
    }
    pub async fn later(&self) -> &str {
        std::future::ready(()).await;
        self.as_str()
    }
    pub async fn first_number(&self) -> &u64 {
        std::future::ready(()).await;
        &self.numbers[0]
    }
}

/// One that borrows, and lends what it borrows only for as long as it is there itself.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct HeldCut<'a> {
    text: &'a str,
}

impl<'a> HeldCut<'a> {
    pub fn new(text: &'a str) -> Self {
        HeldCut { text }
    }
    pub fn short(&self) -> &str {
        self.text
    }
    /// What is borrowed for longer is no copy.
    pub fn whole(&self) -> &'a str {
        self.text
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn name_or<'a>(name: Option<&'a HeldName>, other: &'a str) -> &'a str {
    name.map_or(other, HeldName::as_str)
}
