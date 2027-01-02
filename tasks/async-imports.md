# Async functions of imported crates

## Why

`import-crates-directly` leaves every `async` function of a crate out, with its reason. The bridge itself can do them, but only if the
bridge crate says how to wait (`blood::block_on`), how to start one (`blood::spawn`) and what a thread needs before a call (`blood::enter`),
see `docs/bridge.md` section 2. In the bridges written by hand these are a few lines of Rust for tokio (`conformance/aio/src/lib.rs`).
A user who imports a crate writes no Rust, so somebody else has to say it.

## To be solved

- **Which runtime, and who says so.** A crate does not say which one it needs: some work with any, some panic without tokio.
- **Where the three functions come from.** No name of a crate may be in the driver, the compiler or `std`, so it can't simply know tokio.
- **How many threads** the runtime has, when it starts and when it ends.

## Done when

A Blood program that imports an async crate (`reqwest`, or `moka` with its feature `future`) waits for a call and starts one in the
background, and the user has written no Rust. The entries that are `missing` for this reason in `tests/imports/*/ratchet.tests` move up.
