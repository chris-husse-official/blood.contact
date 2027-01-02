# A stack overflow on a thread of Rust ends the program without a word

**What happens.** Endless recursion in Rust on a thread of Blood ends the program with `blood crash: SIGSEGV .. (possible stack overflow)` and a backtrace. On a thread that Rust has started the program ends with signal 11
and writes nothing. In a program of Rust's own, the thread says `thread .. has overflowed its stack`.

**The smallest example:**

```rust
#[blood::visible]
pub fn endless_on_a_thread() {
    fn endless(n: u64) -> u64 { std::hint::black_box([n; 8])[0] + endless(n + 1) }
    std::thread::spawn(|| endless(0)).join().ok();
}
```

`rust/src/crates/overflow_tests.blood`, "endless recursion on a thread of Rust", has it.

**Why.** The handler of a signal cannot run on the stack that is used up, so each thread needs a second one (`sigaltstack`). Blood gives one to its own threads (`__blood_rt_thread_init`). Rust's `std` gives one to
each thread that it starts, but only if its own `main` has run before (`std::rt::init` sets `NEED_ALTSTACK`), and a library has none.

**What was looked at:**
- `std::thread::add_spawn_hook` (unstable) runs code at the start of each new thread, which could call `sigaltstack`. Hooks belong to the thread that has registered them and to those that it starts, so every thread of
  Blood would have to register one before its first call. That is a check in each call for something that hardly any call needs.
- Running `std::rt::init` before Blood installs its handler: it is private, and `lang_start`, which calls it, also runs what belongs to the end of a program.
- A function of the name `pthread_create` in the library, in front of that of the C library: it would stand in the way of every other library in the program.

**What would solve it:** a function in `std` that says that threads need a second stack, or a hook for all threads of the process.
