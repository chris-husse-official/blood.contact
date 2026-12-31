# Porting a crate: Rust's own tests are the measure

A crate counts as supported when the tests of its public API pass from Blood. For every crate there is a directory at the root of this
repository, and in it a translation of every one of those tests. A tool checks the mapping, so the claim doesn't rest on anybody's word.

## Layout

```
<crate>/
  port.toml        upstream repository, version, commit, licence, features for each target
  bridge/          the Rust side: `#[blood::expose]` lines, as few functions written by hand as possible, each with its reason
  upstream.tests   every test of the upstream crate: id, source file, number of assertions; made by the tool, never by hand
  exclusions.toml  the tests that don't pass, each with its kind and its reason
  src/**.blood     the translated tests, in files named like the Rust files they come from
  pending/         translated tests that don't compile or don't pass yet
gaps.toml          what the bridge can't do yet: each gap once, whatever number of crates it blocks
```

## Rules

1. **Every test.** Unit tests, integration tests and doc tests, as `cargo test -- --list` gives them, for the pinned version, with the features in `port.toml`.
   The upstream suite has to pass in Rust first.
2. **The name is the mapping.** A Blood test has the id of its Rust test as its name. Each id is there exactly once: as a passing test, or in
   `exclusions.toml`. Nothing is in both, nothing is missing, and no Blood test has an id that Rust doesn't have.
3. **Faithful.** The same inputs, the same calls of the crate's API, the same assertions. The tool compares the number of assertions; a difference
   needs a note at the test. A test is never made easier to make it pass: it goes to `pending/` with the gap that stops it.
   Property tests stay property tests, with Blood's own generators.
4. **Exclusions have one of these kinds:**
   - `gap`: names an entry of `gaps.toml`. A translation is in `pending/` where one can be written. The tool runs those that compile,
     and reports a pending test that passes as an error, so that progress is always taken in.
   - `internal`: calls something that isn't public. Names the private item.
   - `rust-only`: checks something that has no meaning in Blood (macro syntax, a trait's object safety). Says what.
   - `target`: not on this target, by the crate's own documentation (tokio's features on wasm).
5. **Baseline.** The number of passing tests of a crate never falls. `docs/coverage.md` is generated: for each crate passing, gap, internal, rust-only.
6. **Licence.** A translated test is a derived work: each directory keeps the upstream licence and names the source.

## The loop

1. **Port** (one agent for each crate, several for a large one, split by test file): bridge, translation, exclusions, gaps. No change of driver or compiler.
2. **Consolidate**: gather the gaps of all crates, merge the ones that are the same, order them by tests unblocked and crates concerned.
3. **Build**: one agent for each gap or group of gaps that share a cause. It changes the driver or the compiler, never a test's meaning, and moves
   the tests that now pass out of `pending/`.
4. **Judge**, before the next round starts:
   - Soundness: an independent reviewer attacks what is new. Critical findings are fixed before anything is built on them.
   - Design: is each addition a general rule, or a special case for one crate? No crate's name in the driver, the compiler or `std`. What became
     redundant is removed. The design document says what the code does.
   - Speed: the benchmarks and the dev loop against the last round's numbers. What got slower is fixed or explained.
   - Faithfulness: a sample of translations, read against the Rust source by somebody who didn't write them.
5. Next round, or the next crate.

## When to stop on a gap

A gap is given up for now, with its evidence in `gaps.toml` and the condition under which it is worth another look, when
- every way that was found to support it is unsound, or
- it needs a change of the Blood language that isn't an extension, or
- two builders came back without progress, or
- it blocks few tests of one crate and needs machinery that nothing else would use.
A given-up gap costs nothing: its tests stay excluded and are counted openly.
