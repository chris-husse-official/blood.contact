//! What has no form in Blood, each beside something that has: it stops nothing else.

use std::any::TypeId;
use std::sync::{Mutex, Weak};

pub fn good(x: u8) -> u8 {
    x + 1
}

pub fn wide(x: &'static dyn std::any::Any) -> bool {
    x.is::<u8>()
}

pub fn show(x: impl crate::Pixel) -> usize {
    drop(x);
    1
}

/// A `String` can be written to, but Blood would not see what is in it.
pub trait Write {
    fn write(&mut self, x: &str);
}

impl Write for String {
    fn write(&mut self, x: &str) {
        self.push_str(x);
    }
}

pub fn print<W: Write>(x: u8, mut to: W) {
    to.write(&x.to_string());
}

pub fn shared(x: Weak<String>) -> usize {
    x.strong_count()
}

pub async fn later() -> u8 {
    1
}

pub const MOST: u8 = 1;

pub static NAME: &str = "front";

#[macro_export]
macro_rules! twice {
    ($x:expr) => {
        $x + $x
    };
}

pub struct Pair<const N: usize> {
    pub all: [u8; N],
}

pub fn pair(x: Pair<2>) -> u8 {
    x.all[0]
}

#[doc(hidden)]
pub struct Hidden;

#[doc(hidden)]
pub use good as hidden_good;

pub mod __private {
    pub fn inside() {}
}

// These two stop a whole library, if they are in it.

pub fn is_text<T: 'static>(x: T) -> bool {
    drop(x);
    TypeId::of::<T>() == TypeId::of::<String>()
}

type Check = Box<dyn Fn() -> bool + Send>;

static KEPT: Mutex<Vec<Check>> = Mutex::new(Vec::new());

pub fn keep<T: Default + PartialEq + Send + 'static>(x: T) {
    KEPT.lock().unwrap().push(Box::new(move || x == T::default()));
}

/// The same bounds, and nothing stays behind.
pub fn is_default<T: Default + PartialEq>(x: T) -> bool {
    x == T::default()
}
