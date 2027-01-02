# A type or a constant in a trait that types of Blood implement

**What is wanted.** A trait of a crate with a type in it is a trait in Blood, without anything by hand:

```rust
#[blood::visible] pub trait Stage { type Out; fn run(&mut self, text: &str) -> Self::Out; }
#[blood::visible] pub fn run_all<S: Stage>(stage: S, texts: &[&str]) -> Vec<S::Out> { .. }
```

**Where it stops.** All types of Blood are `Any<N, P>` to Rust, and `impl Stage for Any<N, P>` has one `Out` for all of them. Two stages with different types would have the same one, so
`(A::Out, B::Out)` could not be told apart. Blood has neither types nor constants in a trait.

**What was tried.** The same trait with a parameter in place of the type, and a wrapper that holds both: `impl<S: StageWith<O>, O> Stage for ByParameter<S, O> { type Out = O; }`. That works for functions, for types
of the crate with such a stage in them, and for constants, which are then one for all: `rust/bridge/src/generics/associated.rs`. It needed the driver to let a trait give a value of a parameter that it has not taken.

**What the driver would have to do.** Write that wrapper itself:

- The type parameter `S` stands for a wrapper around `Any<N, P>` and `Any<M, Q>`, two numbers for one parameter. `erased::stand_in`, `erased::parameter` and the paths in `wrappers/sizes.rs` have one for each.
- The bounds on the type (`type Out: Default`) are needs of the second number, and `S::Out` in a signature is the second parameter, by the name of the type.
- The wrapper has every trait that `Any` has, and those of the crate that Blood implements as well.
- In the view, and so in Blood, it is a trait with a parameter, `trait Stage<Out>`. Blood's side needs no change.
- A `pub type Belt<S: Stage> = ..` has one parameter in Rust and two in Blood, as what it gives is of the second.

**Constants** have to be the same for all types of Blood, since Rust uses them while it compiles. So they stay with the bridge. A function without a value, `fn most() -> usize`, can ask the type.
