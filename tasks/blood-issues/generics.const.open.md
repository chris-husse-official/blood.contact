# A number as a type parameter

**What is wanted.** `pub struct Ring<T, const N: usize>` of a crate is `Ring<T, 8>` in Blood, for any number that the program writes.

**In Blood's tracker:** https://github.com/anomalyco/blood/issues/234, "Support `const` generic parameters". It is open.

**What was tried.** Each of these is refused by the parser, so an import has no way to write such a type or function:

```
struct Ring<const N: u64> { all: [u64; N] }     // syntax_error: `const` is a keyword
fn sum<N>(all: [u64; N]) -> u64 { 0 }           // syntax_error: expected a written-out number as the array's length
fn of(ring: Ring<4>) -> u64 { 0 }               // syntax_error: unsupported word in this position: 4
```

**What Blood would need.** Numbers as type parameters of types and functions, and as the length of an array.

**What is left for the bridge then.** Rust makes code for each number when the library is built. Either the mark says for which numbers that is, and any other one is refused where it is written,
or `cargo blood build` reads from the program which ones it uses.

**Until then** the mark picks the numbers: `pub type Ring8<T> = Ring<T, 8>`, and `with = [take(N = 4), take(N = 8)]` for a function.
