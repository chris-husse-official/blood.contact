# A panic ends the machine on wasm32 with `std` as it comes

**What happens.** `std` for `wasm32-wasip1` and `wasm32-unknown-unknown` is built with `panic = "abort"`. A panic writes its message where there is a standard error, and is then the instruction `unreachable`. Nothing is dropped, and a
program ends with a trap of the machine instead of the exit code 101.

**The smallest example:**

```rust
struct Guard;
impl Drop for Guard { fn drop(&mut self) { /* does not run */ } }

#[blood::visible]
pub fn guarded(n: u32) -> u32 {
    let _guard = Guard;
    assert!(n < 2);
    n
}
```

`driver/tests/wasm.rs`, `a_panic_ends_the_machine`, has it.

**What was tried:**
- `RUSTFLAGS=-Cpanic=unwind` alone: rustc says ``the crate `panic_unwind` does not have the panic strategy `unwind` ``. The library is there, but built to abort.
- The same with `CARGO_UNSTABLE_BUILD_STD=std,panic_unwind` and the component `rust-src`: it works. `catch_unwind` of the wrapper gets the panic, the guard is dropped, and the program of Blood ends with 101. A library for a page
  has no imports then either. The tag `__cpp_exception`, which `std` names and nobody defines, comes from the wrappers (`driver/src/wrappers/runtime.rs`). `a_panic_with_a_std_that_unwinds` tests it, and is ignored where `rust-src` is missing.

**Why it is not the default.** `cargo blood build` would have to build `std` for each crate, which takes a component that few have and a minute, and not every machine for wasm has exceptions.

**What would solve it:** a `std` for wasm32 from Rust that is built to unwind.
