# Blood has no target for wasm32 with threads

**What happens.** Rust has `wasm32-wasip1-threads`, whose `std::thread::spawn` works. Blood builds for `wasm32-wasi` and `wasm32-unknown` only, and a program has one thread there. With Rust's library for `wasm32-wasip1`, and for a page,
`std::thread::Builder::spawn` gives an error, and `std::thread::spawn` panics.

**The smallest example:**

```rust
#[blood::visible]
pub fn has_threads() -> bool {
    std::thread::Builder::new().spawn(|| ()).is_ok()
}
```

It is `false` (`driver/tests/wasm.rs`, `a_thread_is_an_error`).

**What was tried:**
- `cargo blood build --target wasm32-wasip1-threads`: builds. Blood refuses the library, as it was built for another target than `wasm32-wasip1`.
- The same with the target in the view changed by hand: the linker misses `__wasm_init_tls`, `__tls_size` and `__tls_align`. It defines them only with `--shared-memory`, and with that it takes only objects that were compiled with the
  features `atomics` and `bulk-memory`. Those of Blood are not.

**What Blood would need:** a target with these two features and a shared memory that the host gives, an allocator with a lock, a stack and thread-local memory for each thread, `wasi_thread_start`, and an entry latch for each thread
instead of one for the program.
