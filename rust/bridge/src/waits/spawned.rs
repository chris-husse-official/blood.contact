//! Futures of Blood's whose type says what they give: `F::Output`.

pub use std::future::Future;

/// Waited for by what it has from `Future`.
#[cfg_attr(blood, blood::expose(traits = [Future]))]
pub type Task<T> = plainlib::Task<T>;

#[cfg_attr(blood, blood::expose)]
pub use plainlib::go;

#[cfg_attr(blood, blood::expose)]
pub use plainlib::first_then;

/// Drops what it is given, or asks for what that gives and drops it.
#[cfg_attr(blood, blood::visible)]
pub fn unless<F: Future + Send + 'static>(future: F, is_dropped: bool)
where
    F::Output: Send,
{
    if !is_dropped {
        super::block_on(future);
    }
}
