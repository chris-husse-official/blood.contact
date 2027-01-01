# Project agent instructions

Blood programs use Rust crates as if they were packages of Blood. `README.md` has the overview and the layout.

## Read first
- `docs/status.md`: what works, known bugs, the order of work, setup, command times, and the traps.
- `docs/bridge.md`: marks, types, calling convention, safety. Read section 7 before changing the driver.
- `docs/porting.md`: the rules for porting a crate by its own tests.

## Build and test
- The gates name every tool that is missing.
- Setup: `git submodule update --init` (the fork of the compiler, `blood-fork/`), Blood 0.0.28 in `~/.blood/bin/blood`, which
  compiles it, then `just blood`.
- A crate with a directory at the root (`<crate>/bridge`, `package.blood`, `src`) and a package in `e2e/` are found by the gates.
- `just build`, `just check` (fast, calls build; run it often), `just verify` (everything, minutes; at milestones and before a merge).
- The tests of the driver and the tools: `cargo test --release`.
- In the omc pipeline its gates run these; do not run them beside it.

## Conventions
- No name of a crate or of a test in the driver, the compiler or `std`.
- A wrapper written by hand in a port has the line `By hand: <gap>.`
- A new known bug goes into `docs/status.md`. `docs/coverage.md` is generated: `just coverage`.
- `rust-out/` and `logs/` are not tracked, `blood-fork/` is a submodule. A `rust-out/` cannot be moved.
