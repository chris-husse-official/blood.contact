# `url`, as it is today

The crate [url](https://crates.io/crates/url) 2.5.9 with its default features, imported by its name in [`package.blood`](package.blood) alone. 261 functions
are there and 236 are left out: `blood rust url` lists them, each with its reason.

[`ratchet.tests`](ratchet.tests) has each test and how far it comes. `just import url` runs them all and keeps it up to date.

- **Source:** https://github.com/servo/rust-url, tag `v2.5.9`, `url/`. Each test has the name that `cargo test -- --list` gives it there.
- **Licence:** MIT or Apache-2.0, as the crate's own: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE). A translated test is a derived work.

The files in `src/tests/data/` are those of the crate's `tests/`, unchanged. `missing/tests/wpt_tests/main.blood` reads them.

## What is not translated

Of 139 tests, 1 calls something that the crate keeps to itself, and 2 are about Rust only: the size of a type, a macro, another crate, a feature that is not imported, or an example that must not compile or does not run.

| File | Calls something private | For example | About Rust only |
|---|---|---|---|
| `src/lib.rs` |  |  | 1 |
| `src/slicing.rs` | 1 | `count_digits` |  |
| `tests/` |  |  | 1 |
