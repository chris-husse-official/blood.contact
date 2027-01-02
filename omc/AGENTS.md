# Project agent instructions

Blood programs use Rust crates as if they were packages of Blood. `README.md` has the overview and the layout.

## Read first
- `features.toml` (`just features`): what of Rust works from Blood, what does not, and why. The first ratchet: nothing in it may fall.
- `docs/status.md`: what works, known bugs, the order of work, setup, command times, and the traps.
- `docs/bridge.md`: marks, types, calling convention, safety. Read section 7 before changing the driver.
- `docs/add-crate.md`: how to add a crate. Read it before you work on one.

## Build and test
- The gates name every tool that is missing.
- Setup: `git submodule update --init` (the fork of the compiler, `blood-fork/`), Blood 0.0.28 in `~/.blood/bin/blood`, which
  compiles it, then `just blood`.
- The gates test the bridge with our own Rust: `rust/`, `kinds` and `kept`. The suites of crates are in no local gate: `just port <crate>` runs one, when you work on that crate
  or change what it uses. It fails if a test in `<crate>/ratchet.tests` is gone.
- The crates of `tests/imports/` are imported as they are, and their tests are in no gate either: `just import <name>` runs those of one, when somebody works on that crate or changes the import. A stage that falls there is an error.
- `just build`, `just check` (fast, calls build; run it often), `just verify` (everything, minutes; once before `main` is pushed, not in the work on a feature).
- The tests of the driver and the tools: `cargo test --release`.
- A pull request to `main` runs `check`, `verify`, the suite of every crate, every example and the website (`just site`) on GitHub, and merges only if `all green` is green. A new crate or example has its job by itself. Push `blood-fork/` first.
- In the omc pipeline its gates run these; do not run them beside it.

## Conventions
- Whoever tries to build a `no` or `never` of `features.toml` and fails creates the issue and links it there. Nobody creates issues for what was not tried.
- Every feature of the bridge, and every bug that a crate has shown, has its smallest case in `rust/bridge/src` with a test in `rust/src`, or in `rust/refused`. Work on a crate is not done without it.
- The website shows code only from tested files, by reference, and `landing_page/references.lock` keeps each piece with the text beside it and why it fits. When `just check` or the
  build of the site says that one is open: `just site-review`, read what has changed in the code and in the text beside it, correct the text if it no longer fits, and only then
  `just site-accept '<reference>' "<why it fits>"`, one at a time. It does not matter whether the code is committed.
  `just site-drop '<reference>'` takes out an entry that nothing uses. [landing_page/README.md](../landing_page/README.md#add-an-example) says how to add an example and show a part of it. Never accept what you have not read, in a loop, or to make a gate green.
- No test may depend on how fast the machine is: no upper limits of time, no "not yet" after a pause.
- Each kind of value has its own module: `driver/src/kinds/<kind>/` and `<kind>.blood` in the fork's `compiler/rustimport/`. The files that ask all kinds only call these. Moved code is checked with `tools/same.py`.
- No name of a crate or of a test in the driver, the compiler or `std`.
- A wrapper written by hand in a port has the line `By hand: <gap>.`
- A new known bug goes into `docs/status.md`. `docs/coverage.md` is generated: `just coverage`.
- `rust-out/` and `logs/` are not tracked, `blood-fork/` is a submodule. A `rust-out/` cannot be moved.
- This is a public open source project. Docs, comments and commit messages are for a stranger who has just cloned it: what is true now, and how to do a thing. No stories of how the work went, no notes about the organisation of agents, no paths or load of somebody's machine.
