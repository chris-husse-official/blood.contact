//! One value for many: `Arc`, its `Weak`, and a `Mutex`.

use std::sync::{Arc, Mutex, Weak};

/// Whoever holds one can read the value. It ends with the last one.
#[cfg_attr(blood, blood::expose)]
pub type Shared<T> = Arc<T>;

/// Knows whether the value is still there, and does not keep it.
#[cfg_attr(blood, blood::expose)]
pub type Watcher<T> = Weak<T>;

/// What `*shared` is in Rust.
#[cfg_attr(blood, blood::visible)]
pub fn value<T>(of: &Shared<T>) -> &T {
    of
}

#[cfg_attr(blood, blood::expose(methods = [new, into_inner, get_mut]))]
pub type Locked<T> = Mutex<T>;

/// Rust's guard would have to go back to the thread that it is from. A closure cannot forget it.
#[cfg_attr(blood, blood::visible)]
pub fn locked<T, R>(of: &Locked<T>, change: impl FnOnce(&mut T) -> R) -> R {
    change(&mut of.lock().unwrap_or_else(|broken| broken.into_inner()))
}
