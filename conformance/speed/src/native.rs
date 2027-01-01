//! The same calls as in `e2e/speed`, made by Rust. A `#[inline(never)]` function stands between the loop and what
//! it calls, as the wrapper does for Blood. Both sides look at one number of each result.

use crate::*;
use std::hint::black_box;
use std::time::Instant;

fn time<T>(rounds: u64, mut call: impl FnMut(u64) -> T) -> u64 {
    let start = Instant::now();
    for i in 0..rounds {
        black_box(call(i));
    }
    start.elapsed().as_nanos() as u64
}

/// `far!(f(a: A, ..) -> R)`: calls `f` across a boundary the optimizer cannot look through.
macro_rules! far {
    (|$($a:ident: $t:ty),*| -> $r:ty $body:block) => {{
        #[inline(never)]
        fn far($($a: $t),*) -> $r $body
        far
    }};
}

/// Nanoseconds that `rounds` calls of case number `case` take, and 0 for a number that is none.
#[cfg_attr(blood, blood::visible)]
pub fn native(case: u32, rounds: u64) -> u64 {
    let mut track = Track::new("a track");
    let t = black_box(&mut track);
    let p = black_box(Point { x: 3.0, y: 4.0 });
    let short = black_box("a short text");
    let long = black_box("0123456789abcdef".repeat(64));
    match case {
        0 => {
            let f = far!(|t: &Track| -> u64 { t.len() });
            time(rounds, |_| f(black_box(t)))
        }
        1 => {
            let f = far!(|t: &mut Track| -> () { t.touch() });
            time(rounds, |_| f(black_box(t)))
        }
        2 => {
            let f = far!(|t: &Track, by: f64, plus: u64| -> f64 { t.scaled(by, plus) });
            time(rounds, |i| f(black_box(t), 2.0, i))
        }
        3 => {
            let f = far!(|t: &mut Track, p: Point| -> () { t.push(p) });
            time(rounds, |_| f(black_box(t), p))
        }
        4 => {
            let f = far!(|a: Point, b: Point| -> Point { midpoint(a, b) });
            time(rounds, |_| f(black_box(p), p).y)
        }
        5 => {
            let f = far!(|t: &Track, x: f64| -> Side { t.side(x) });
            time(rounds, |_| f(black_box(t), 3.0))
        }
        6 => {
            let f = far!(|t: &Track, i: u64| -> Option<Point> { t.point(i) });
            time(rounds, |_| f(black_box(t), 0).map_or(0.0, |q| q.y))
        }
        7 | 8 => {
            let f = far!(|t: &Track, i: u64| -> Result<f64, TrackError> { t.height(i) });
            time(rounds, |_| f(black_box(t), if case == 7 { 0 } else { 5000 }).unwrap_or(0.0))
        }
        9 | 10 => {
            let f = far!(|text: &str| -> u64 { text_len(text) });
            let text = if case == 9 { short } else { &long };
            time(rounds, |_| f(black_box(text)))
        }
        11 => {
            let f = far!(|t: &Track| -> &str { t.name() });
            time(rounds, |_| f(black_box(t)).len())
        }
        12..=14 => {
            let f = far!(|len: u32| -> String { text(len) });
            let len = [0, 16, 10_000][case as usize - 12];
            time(rounds, |_| f(black_box(len)).len())
        }
        15..=17 => {
            let f = far!(|len: u32| -> Vec<u32> { numbers(len) });
            let len = [0, 16, 10_000][case as usize - 15];
            time(rounds, |_| f(black_box(len)).len())
        }
        18 => {
            let f = far!(|name: &str| -> Track { Track::new(name) });
            time(rounds, |_| f(black_box(short)))
        }
        // A Rust program would keep a value of this size in a `Box` if it moves it around.
        19 => {
            let f = far!(|seed: u64| -> Large { Large::new(seed) });
            time(rounds, |i| f(i))
        }
        20 => {
            let f = far!(|rope: &mut Rope, at: usize, text: &str| -> () { rope.insert(at, text) });
            let mut rope = Rope::from_str(&long);
            time(rounds, |i| f(black_box(&mut rope), i as usize, black_box("ab")))
        }
        21 => {
            let f = far!(|rope: &Rope| -> usize { rope.len_chars() });
            let rope = Rope::from_str(&long);
            time(rounds, |_| f(black_box(&rope)))
        }
        22 => {
            let f = far!(|rope: &Rope, a: usize, b: usize| -> RopeSlice<'_> { rope_slice(rope, a, b) });
            let rope = Rope::from_str(&long);
            time(rounds, |_| f(black_box(&rope), 10, 500).len_chars())
        }
        23 => {
            let f = far!(|bpe: &CoreBPE, text: &str| -> Vec<u32> { bpe.encode_ordinary(text) });
            let bpe = tiktoken_rs::cl100k_base_singleton();
            time(rounds, |_| f(black_box(bpe), black_box(SENTENCE)).len())
        }
        // Blood's closure is behind a pointer, and so are these. From 29 on, they are not, and Rust inlines them.
        24 => {
            let f: &dyn Fn(u64) -> u64 = black_box(&|i| i ^ 5);
            time(rounds, |_| sum_of(1000, f))
        }
        25 => {
            let mut g = |n: &u64| n ^ 5;
            let f: &mut dyn FnMut(&u64) -> u64 = black_box(&mut g);
            time(rounds, |_| sort_numbers(&mut *f))
        }
        26 => {
            let mut g = |n: &u64| n % 3 == 0;
            let f: &mut dyn FnMut(&u64) -> bool = black_box(&mut g);
            time(rounds, |_| retain_numbers(&mut *f))
        }
        27 => {
            let mut g = |c: &Captures<'_>| short_text(c.len());
            let f: &mut dyn FnMut(&Captures<'_>) -> String = black_box(&mut g);
            time(rounds, |_| replace_words(&mut *f))
        }
        28 => {
            let kept = keep(|i| i ^ 5);
            time(rounds, |_| black_box(&kept).sum_of(1000))
        }
        29 => time(rounds, |_| sum_of(black_box(1000), |i| i ^ 5)),
        30 => time(rounds, |_| sort_numbers(|n| n ^ 5)),
        31 => time(rounds, |_| retain_numbers(|n| n % 3 == 0)),
        32 => time(rounds, |_| replace_words(|c| short_text(c.len()))),
        33 | 34 => {
            let f = far!(|name: &str| -> Option<Track> { found(name) });
            let name = if case == 33 { "" } else { short };
            time(rounds, |_| f(black_box(name)))
        }
        35 => {
            let f = far!(|track: Option<Track>| -> u64 { finished(track) });
            time(rounds, |_| f(black_box(None)))
        }
        _ => 0,
    }
}

fn short_text(groups: usize) -> String {
    if groups == 1 { "word".into() } else { "words".into() }
}

const SENTENCE: &str = "The quick brown fox jumps over the lazy dog, twice a day, and thinks nothing of it.";
