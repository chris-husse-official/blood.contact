//! `fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<R>`: what a future is made of. For Blood it is a function
//! that waits, as an `async` one that gives `R`: the wrapper makes the future, which asks the function again and again until it is
//! ready. Blood gives no `Context`.

pub mod make;
pub mod take;
