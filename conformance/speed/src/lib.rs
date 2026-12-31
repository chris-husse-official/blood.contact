//! What `just bench` measures: calls that do next to nothing, so that their time is the time of the boundary, and
//! some real ones. [`native`] times the same calls made by Rust.

pub mod native;

use regex::Regex;
use std::sync::OnceLock;

#[cfg_attr(blood, blood::expose(methods = [from_str, insert, len_chars]))]
pub use ropey::Rope;

#[cfg_attr(blood, blood::expose(methods = [len_chars]))]
pub use ropey::RopeSlice;

#[cfg_attr(blood, blood::expose(methods = [encode_ordinary]))]
pub use tiktoken_rs::CoreBPE;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Right,
}

#[cfg_attr(blood, blood::visible)]
pub enum TrackError {
    NoPoint { index: u64 },
}

#[cfg_attr(blood, blood::visible)]
pub struct Track {
    name: String,
    points: Vec<Point>,
    touches: u64,
}

impl Track {
    /// A track with one point.
    pub fn new(name: &str) -> Track {
        Track { name: name.to_string(), points: vec![Point { x: 1.0, y: 2.0 }], touches: 0 }
    }
    pub fn len(&self) -> u64 {
        self.points.len() as u64
    }
    pub fn touch(&mut self) {
        self.touches = self.touches.wrapping_add(1);
    }
    pub fn scaled(&self, by: f64, plus: u64) -> f64 {
        self.touches as f64 * by + plus as f64
    }
    /// Starts again at 1024 points, so that memory does not grow with the number of calls.
    pub fn push(&mut self, p: Point) {
        if self.points.len() == 1024 {
            self.points.clear();
        }
        self.points.push(p);
    }
    pub fn side(&self, x: f64) -> Side {
        if x < self.points[0].x { Side::Left } else { Side::Right }
    }
    pub fn point(&self, i: u64) -> Option<Point> {
        self.points.get(i as usize).copied()
    }
    pub fn height(&self, i: u64) -> Result<f64, TrackError> {
        self.points.get(i as usize).map(|p| p.y).ok_or(TrackError::NoPoint { index: i })
    }
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// An object without a heap of its own, of the size of a large iterator or a hash state.
#[cfg_attr(blood, blood::visible)]
pub struct Large {
    words: [u64; 433],
}

impl Large {
    pub fn new(seed: u64) -> Large {
        let mut words = [0; 433];
        words[seed as usize % 433] = seed;
        Large { words }
    }
    pub fn first(&self) -> u64 {
        self.words[0]
    }
}

/// A track, or none for an empty name.
#[cfg_attr(blood, blood::visible)]
pub fn found(name: &str) -> Option<Track> {
    if name.is_empty() { None } else { Some(Track::new(name)) }
}

/// Takes the track, and there may be none.
#[cfg_attr(blood, blood::visible)]
pub fn finished(track: Option<Track>) -> u64 {
    track.map_or(0, |t| t.len())
}

#[cfg_attr(blood, blood::visible)]
pub fn midpoint(a: Point, b: Point) -> Point {
    Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 }
}

#[cfg_attr(blood, blood::visible)]
pub fn text_len(text: &str) -> u64 {
    text.len() as u64
}

#[cfg_attr(blood, blood::visible)]
pub fn text(len: u32) -> String {
    "x".repeat(len as usize)
}

#[cfg_attr(blood, blood::visible)]
pub fn numbers(len: u32) -> Vec<u32> {
    vec![7; len as usize]
}

#[cfg_attr(blood, blood::visible)]
pub fn rope_slice(rope: &Rope, start: usize, end: usize) -> RopeSlice<'_> {
    rope.slice(start..end)
}

/// Takes a while: it reads a table of 100,000 entries.
#[cfg_attr(blood, blood::visible)]
pub fn cl100k() -> CoreBPE {
    tiktoken_rs::cl100k_base().expect("the table is part of the crate")
}

#[cfg_attr(blood, blood::visible)]
pub fn sum_of(n: u64, f: impl Fn(u64) -> u64) -> u64 {
    (0..n).fold(0, |sum, i| sum.wrapping_add(f(i)))
}

/// A closure that Rust keeps.
#[cfg_attr(blood, blood::visible)]
pub struct Kept(Box<dyn Fn(u64) -> u64 + Send + Sync>);

#[cfg_attr(blood, blood::visible)]
pub fn keep(f: impl Fn(u64) -> u64 + Send + Sync + 'static) -> Kept {
    Kept(Box::new(f))
}

impl Kept {
    pub fn sum_of(&self, n: u64) -> u64 {
        sum_of(n, &self.0)
    }
}

/// 100,000 numbers in no order.
fn mixed() -> &'static [u64] {
    static ALL: OnceLock<Vec<u64>> = OnceLock::new();
    ALL.get_or_init(|| (0..100_000u64).map(|i| i.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 20).collect())
}

/// Sorts a copy of the numbers with `sort_by_key`, and gives the first.
#[cfg_attr(blood, blood::visible)]
pub fn sort_numbers(key: impl FnMut(&u64) -> u64) -> u64 {
    let mut all = mixed().to_vec();
    all.sort_by_key(key);
    all[0]
}

/// How many of the numbers `Vec::retain` leaves.
#[cfg_attr(blood, blood::visible)]
pub fn retain_numbers(keep: impl FnMut(&u64) -> bool) -> u64 {
    let mut all = mixed().to_vec();
    all.retain(keep);
    all.len() as u64
}

#[cfg_attr(blood, blood::expose(methods = [len]))]
pub use regex::Captures;

/// Replaces the 1,000 words of a text with `Regex::replace_all`, and gives the length of the result.
#[cfg_attr(blood, blood::visible)]
pub fn replace_words(replacement: impl FnMut(&Captures<'_>) -> String) -> u64 {
    static WORDS: OnceLock<(Regex, String)> = OnceLock::new();
    let (regex, text) = WORDS.get_or_init(|| (Regex::new("[a-z]+").unwrap(), "some words ".repeat(500)));
    regex.replace_all(text, replacement).len() as u64
}
