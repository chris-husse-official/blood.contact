# Project agent instructions

Blood programs use Rust crates as if they were packages of Blood. `README.md` has the overview and the layout.

## Read first
- `docs/status.md`: what works, known bugs, the order of work, setup, command times, and the traps.
- `docs/bridge.md`: marks, types, calling convention, safety. Read section 7 before changing the driver.
- `docs/porting.md`: the rules for porting a crate by its own tests.

## Build and test
- The gates name every tool that is missing. On NixOS, or with nix, `nix run .` opens a shell that has them all.
- Setup: `git submodule update --init` (the fork of the compiler, `blood-fork/`), Blood 0.0.28 in `~/.blood/bin/blood`, which
  compiles it, then `just blood`.
- After a change in Rust or the driver: `just rust`. After a change in Blood: `just test`.
- Before a commit: `just full`, and `just wasm` if the driver or the import changed. After a merge also `just kinds`.
- The tests of the driver and the tools: `cargo test --release`.
- In the omc pipeline its gates run these; do not run them beside it.

## Conventions
- No name of a crate or of a test in the driver, the compiler or `std`.
- A wrapper written by hand in a port has the line `By hand: <gap>.`
- A new known bug goes into `docs/status.md`. `docs/coverage.md` is generated: `just coverage`.
- `rust-out/` and `logs/` are not tracked, `blood-fork/` is a submodule. A `rust-out/` cannot be moved.
