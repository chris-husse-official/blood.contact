//! Lists of any type of Blood, and more containers of Rust's libraries.

pub mod copies;
pub mod graphs;
pub mod lists;
pub mod more;
pub mod native;
pub mod shared;
pub mod texts;
pub mod tokens;

/// See [`heap::in_use`].
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    heap::in_use()
}
