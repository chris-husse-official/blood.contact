# A function of a trait cannot call the library that gives it an object

**What is wanted.** A trait of a Rust library whose functions get an object of it, as most traits for extensions have:

```rust
#[blood::visible] pub trait Plugin { fn build(&self, app: &mut App); }
```

In Blood the `impl` is there to call `app.add_system(..)`. That needs the service of the library, `needs { bevy.Rust }`.

**Where it stops.** The object crosses, and can be kept, moved on and given back (`rust/src/generics/helped_traits_tests.blood`). No method of it can be
called: an `impl` of a trait declares no `needs`, and only `main` or a test may `provide` the library. Smallest example, without an import:

```
service Log { fn note(x: u64) -> u64; }
trait Keeper { fn look(this: Self, by: u64) -> u64 needs { Log } }
```

`old_syntax: trait method 'look' cannot declare 'needs'; traits are strictly pure - use a 'service' and 'layer' for capability-bearing operations`

The same stops a type of Rust's from having the trait in Blood: `fn area<S: rust.Shape>(x: S)` cannot be called with a `rust.Circle`, as its `area` is a call of the
library. An `impl rust.Shape for rust.Circle` by hand is an `orphan_impl`, and one that the compiler renders would have the body that is refused here.

`a == b` and `a < b` for two objects stop at the same: they go through `std.Eq` and `std.Ord`, whose functions have no `needs`.

**What was tried.**

- `provide { rust.Rust } { by.alive() }` in the body of the `impl`: `service_wiring`. That is right, as anybody could take the library so without having got it.
- `needs` on the function of the trait, as above: refused when the file is read.

**What Blood would need.** One of:

- `needs` on a function of a trait that the compiler renders for a Rust library, for the service of that library alone. Whoever calls such a function in Blood would have to
  hold it. Rust calls it only inside of a call of the library, whose caller holds it.
- A `layer` in place of the `impl`: then the library would take a layer instead of a type, and the values of the type would have to come with it.

**Until then** the bridge takes closures in place of the trait: `app.add_plugin(state, { state, mut app => .. })`. A closure holds what the function around it holds.
