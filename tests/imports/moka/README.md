# `moka`, as it is today

The crate [moka](https://crates.io/crates/moka) 0.12.16 with the feature `sync`, imported by its name in [`package.blood`](package.blood) alone. 74 functions
are there and 119 are left out: `blood rust moka` lists them, each with its reason.

[`ratchet.tests`](ratchet.tests) has each test and how far it comes. `just import moka` runs them all and keeps it up to date.

- **Source:** https://github.com/moka-rs/moka, tag `v0.12.16`. Each test has the name that `cargo test -- --list` gives it there.
- **Licence:** MIT or Apache-2.0, as the crate's own: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE). A translated test is a derived work.

One test fails by design: a trap of Blood in a closure ends the program, where Rust unwinds and the cache goes on (`closure.trap_inside` in `features.toml`).

## What is not translated

Of 160 tests, 62 call something that the crate keeps to itself, 13 are about Rust only: the size of a type, a macro, another crate, a feature that is not imported, or an example that must not compile or does not run, and 12 depend on the speed of the machine, which no test here may.

| File | Calls something private | For example | About Rust only | Depends on the speed |
|---|---|---|---|---|
| `src/cht/map/bucket.rs` | 1 | `cht::map::bucket::BucketArray` |  |  |
| `src/cht/segment.rs` | 22 | `cht::segment::HashMap` |  |  |
| `src/common/concurrent/arc.rs` | 3 | `MiniArc` |  |  |
| `src/common/concurrent/entry_info.rs` | 3 | `EntryInfo` |  |  |
| `src/common/deque.rs` | 5 | `Deque` |  |  |
| `src/common/frequency_sketch.rs` | 6 | `FrequencySketch` |  |  |
| `src/common/time/instant.rs` | 2 | `common::time::Instant` |  |  |
| `src/common/timer_wheel.rs` | 2 | `TimerWheel` |  |  |
| `src/lib.rs` |  |  | 2 |  |
| `src/sync/base_cache.rs` | 5 | `BaseCache` |  |  |
| `src/sync/builder.rs` |  |  | 6 |  |
| `src/sync/cache.rs` | 12 | the mock clock (`Clock::mock`, `CacheBuilder::clock`) | 3 | 9 |
| `src/sync/segment.rs` | 1 | `reconfigure_for_testing`: it counts uses from the start, and without that another entry is admitted | 1 | 3 |
| `tests/` |  |  | 1 |  |
