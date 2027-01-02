# `from {}` on a function of a trait

**What is wanted.** `fn kind(&self) -> &'static str` in a trait of Rust's that types of Blood implement. As a function of Blood it is `fn kind(this: Self) -> view str from {}`.

**Where it stops.** The checker takes `from {}` on a function and on a closure, and not on a function of a trait or a service:

```
trait Named { fn name(this: Self) -> view str from {} }
```

`unsupported_type: the operation name's result is a view or slice, and 'from {}' on one is not yet supported (a static-backed view genuinely borrows nothing)`
(`compiler/check/sig/node/export.blood`)

**What was tried.** The driver and the compiler's import had it all but for that: the trait was rendered with `from {}`, and the contract of the trait was refused with this
message. Saying `from { this }` instead would be wrong: Rust keeps a `&'static str` after the value is gone.

**What Blood would need.** The same as for a function: each `impl` is held to a view that borrows nothing.

**Until then** the trait in the bridge gives a `String`, or the bridge leaks a copy of it once per type.
