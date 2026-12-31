//! What Rust prints of Blood's values, values that Rust makes, and values under a text.

use std::collections::HashMap;
use std::fmt::{Debug, Display};
use std::hash::Hash;

#[cfg_attr(blood, blood::expose)]
pub type Table<K: Hash + Eq, V> = HashMap<K, V>;

/// A `str` finds a `String`.
#[cfg_attr(blood, blood::expose)]
pub type Names<V> = HashMap<String, V>;

/// As `{:?}` writes a list.
#[cfg_attr(blood, blood::visible)]
pub fn printed<T: Debug>(values: &[T]) -> String {
    format!("{values:?}")
}

/// To the right, in `width` places.
#[cfg_attr(blood, blood::visible)]
pub fn padded<T: Display>(value: &T, width: usize) -> String {
    format!("{value:>width$}")
}

/// Stops in the middle of a text.
#[cfg_attr(blood, blood::visible)]
pub fn starts_with<T: Display>(value: &T, start: &str) -> bool {
    struct Start<'a>(&'a str);
    impl std::fmt::Write for Start<'_> {
        fn write_str(&mut self, text: &str) -> std::fmt::Result {
            let count = self.0.len().min(text.len());
            let same = text.as_bytes()[..count] == self.0.as_bytes()[..count];
            self.0 = if same { &self.0[count..] } else { self.0 };
            if same && !self.0.is_empty() { Ok(()) } else { Err(std::fmt::Error) }
        }
    }
    let mut left = Start(start);
    let _ = std::fmt::write(&mut left, format_args!("{value}"));
    left.0.is_empty()
}

/// The value for the key, which is the default one if there was none.
#[cfg_attr(blood, blood::visible)]
pub fn at<K: Hash + Eq, V: Default>(table: &mut Table<K, V>, key: K) -> &mut V {
    table.entry(key).or_default()
}

/// Takes all values out and leaves default ones.
#[cfg_attr(blood, blood::visible)]
pub fn taken<T: Default>(values: &mut [T]) -> Vec<T> {
    values.iter_mut().map(std::mem::take).collect()
}

/// A default value for each number, in which `change` is called, too.
#[cfg_attr(blood, blood::visible)]
pub fn defaults<T: Default>(count: usize, mut change: impl FnMut(&mut T)) -> Vec<T> {
    let mut all: Vec<T> = Vec::new();
    all.resize_with(count, T::default);
    all.iter_mut().for_each(&mut change);
    all.push(T::default());
    all
}

/// Another thread makes the value, which cannot know of which type.
#[cfg_attr(blood, blood::visible)]
pub fn made_elsewhere<T: Default + Send>() -> T {
    std::thread::scope(|s| s.spawn(T::default).join().unwrap_or_else(|why| std::panic::resume_unwind(why)))
}
