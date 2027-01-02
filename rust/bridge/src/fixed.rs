//! Constants and statics, of a module, a type and a trait. For Blood each is a function without parameters.

use std::collections::VecDeque;
use std::sync::LazyLock;
use std::sync::atomic::AtomicU32;

#[cfg_attr(blood, blood::visible)]
pub const FIXED_MOST: u32 = 7;
#[cfg_attr(blood, blood::visible)]
pub const FIXED_NAME: &str = "seven";
#[cfg_attr(blood, blood::visible)]
pub const FIXED_PAIR: (i8, Option<char>) = (-1, Some('x'));
/// Too long for an array of Blood's.
#[cfg_attr(blood, blood::visible)]
pub const FIXED_TABLE: [u16; 1000] = {
    let mut all = [0; 1000];
    let mut i = 0;
    while i < 1000 {
        all[i] = i as u16 * 2;
        i += 1;
    }
    all
};
#[cfg_attr(blood, blood::visible)]
pub const FIXED_SPOT: FixedSpot = FixedSpot { x: 1, words: &["a", "b"] };

#[cfg_attr(blood, blood::visible)]
pub struct FixedSpot {
    pub x: u8,
    words: &'static [&'static str],
}

impl FixedSpot {
    pub fn words(&self) -> String {
        self.words.join(" ")
    }
}

#[cfg_attr(blood, blood::expose)]
pub use std::f64::consts::PI;

#[cfg_attr(blood, blood::expose(methods = [new, load, fetch_add, store]))]
pub use std::sync::atomic::AtomicU16;
#[cfg_attr(blood, blood::expose(data))]
pub use std::sync::atomic::Ordering as FixedOrdering;
#[cfg_attr(blood, blood::visible)]
pub static FIXED_LIMIT: AtomicU16 = AtomicU16::new(10);

/// A new one each time: nobody sees what somebody else has added.
#[cfg_attr(blood, blood::visible)]
pub const FIXED_FRESH: FixedCount = FixedCount { count: AtomicU32::new(5) };
/// The one of the program.
#[cfg_attr(blood, blood::visible)]
pub static FIXED_SHARED: FixedCount = FixedCount { count: AtomicU32::new(5) };

#[cfg_attr(blood, blood::visible)]
pub struct FixedCount {
    count: AtomicU32,
}

impl FixedCount {
    /// What a new one starts with.
    pub const START: u32 = 5;
    pub const EMPTY: FixedCount = FixedCount { count: AtomicU32::new(0) };
    /// Blood has no name for it.
    #[cfg_attr(blood, blood::skip)]
    pub const ORDER: std::sync::atomic::Ordering = std::sync::atomic::Ordering::Relaxed;

    pub fn add(&self, n: u32) -> u32 {
        self.count.fetch_add(n, Self::ORDER) + n
    }
}

#[cfg_attr(blood, blood::visible)]
pub static FIXED_WORD: &str = "a word";
#[cfg_attr(blood, blood::visible)]
pub static FIXED_ROW: [u64; 300] = [3; 300];
#[cfg_attr(blood, blood::visible)]
pub static FIXED_LAZY: LazyLock<FixedCount> = LazyLock::new(|| FixedCount { count: AtomicU32::new(100) });
#[cfg_attr(blood, blood::visible)]
pub static FIXED_LAZY_TEXT: LazyLock<String> = LazyLock::new(|| "made ".repeat(2));

/// A ring with room for some values, whose number its type says.
pub struct Ring<T, const N: usize>(VecDeque<T>);

impl<T, const N: usize> Ring<T, N> {
    pub const ROOM: usize = N;
    pub const NEW: Self = Ring(VecDeque::new());

    pub fn push(&mut self, value: T) -> bool {
        let fits = self.0.len() < N;
        if fits {
            self.0.push_back(value);
        }
        fits
    }
    pub fn pop(&mut self) -> Option<T> {
        self.0.pop_front()
    }
}

#[cfg_attr(blood, blood::expose(methods = [ROOM, NEW, push, pop]))]
pub type FixedRing<T> = Ring<T, 2>;

pub trait FixedMark {
    const MARK: u8;
    const LABEL: &'static str = "no label";
    fn twice(&self) -> u8 {
        Self::MARK * 2
    }
}

pub trait FixedOf<X> {
    const WEIGHT: X;
}

impl<T, const N: usize> FixedMark for Ring<T, N> {
    const MARK: u8 = N as u8;
}
impl<T, const N: usize> FixedOf<i16> for Ring<T, N> {
    const WEIGHT: i16 = -3;
}
impl<T, const N: usize> FixedOf<u64> for Ring<T, N> {
    const WEIGHT: u64 = 4;
}

#[cfg_attr(blood, blood::expose(traits = [FixedMark, FixedOf]))]
pub type FixedWide<T> = Ring<T, 9>;
