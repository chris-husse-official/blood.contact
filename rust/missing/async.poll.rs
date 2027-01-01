// refused: `f` cannot be exposed: `x` has the type `Context<'_>`, which is not exposed to Blood: re-export it with `#[blood::expose] pub use`
#[blood::visible] pub fn f(x: &mut std::task::Context<'_>) -> std::task::Poll<u8> { loop {} }
