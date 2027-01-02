---
name: import-crate
description: "Add a Rust crate to tests/imports/ as it is today: import it directly, translate its public-facing tests to Blood, and record the stage of each in a ratchet. `/import-crate <name>`. Adds no support and writes no Rust."
---

# import-crate

It records what a user of Blood can do with this crate **today**. The result is a Blood package that names the crate in `package.blood`, with the crate's own public-facing tests in
Blood, and `ratchet.tests`, which has the stage of each test. Later work on the bridge moves the stages up.

**It never adds support.** No Rust is written, and nothing in `driver/`, `cargo-blood/` or `blood-fork/` changes. A crate that can do little today gets a ratchet that says so.

## Layout

```
tests/imports/<name>/
  package.blood        names the crate with its exact version and the features that its tests need
  Cargo.lock           made by the first build, committed
  LICENSE*             that of the crate: a translated test is a derived work
  README.md            what is imported, where the tests come from, what is not public-facing
  src/                 tests that compile, in files named like the Rust files they come from
  src/support_tests.blood   helpers, if there are any
  missing/             one file for each test that does not compile yet. The folder names the file it will move to:
                       missing/civil/date_tests/<any>.blood goes into src/civil/date_tests.blood
  ratchet.tests        written by `just import`, never by hand
```

| Stage | Meaning |
|---|---|
| `missing` | doesn't compile. Its file begins with `// missing: <id>`, a feature of `features.toml` that is not `yes` |
| `fails` | compiles, and the result is wrong, or it traps or crashes |
| `passes` | |

`just import <name>` builds the package, runs every test, tries each file in `missing/` by itself, and writes the ratchet. A stage that falls, or a test that is gone, is an error. A file in `missing/` that compiles now is moved by it. No gate runs it.
Why each test fails or is missing stands in `reasons.txt` in its work folder, `target/e2e/import-<name>/`.

## Steps

1. **The crate.** Take the newest version that can be imported, written as `version: "=1.2.0"`, and the features that a user would want. Create `package.blood`, run `blood build`, and read
   `blood rust <name>`: what is there, what is left out, and why. If the newest version can't be built, take the one before, and say why in `README.md`.
   If the import says that a type belongs to another crate that is not named, add that crate to `crates`, with the version that is in the lock file. If tests of the crate depend on the version of a dependency, name that too, with the version of
   the crate's own lock file: try the test in Rust with both before you call it a bug.
2. **The list of tests.** Fetch the source of exactly this version, in a folder of its own under `.cache/`, and run `cargo test -- --list` there with the same features, and `cargo test --doc -- --list`. A package from crates.io often
   lacks `tests/`: then take the repository at the version's tag. Each name that is listed is in one of three groups:
   - **public-facing:** uses only what the crate makes public. All of `tests/`, all examples in the documentation, and the unit tests of which that is true.
   - **not public-facing:** calls something private. Counted in `README.md` by file, with one of the private items.
   - **about Rust only:** checks `Send`, a macro's syntax, that something does not compile (`compile_fail`), or is `no_run` or `ignore`. Counted in the same table.
   A test that needs something to be still there after a pause, or a `debug_assert!`, is counted there too, with that reason. One function of `rstest` with its cases is one test, with a table.
3. **Support.** What several tests need goes into `src/support_tests.blood` before anything is translated. Copy from another crate's, don't invent: `indexmap/src/support_tests.blood` has most of it.
4. **Translate** every public-facing test. The id that cargo lists is its name, and the file is named like the Rust file (the table at rule 2 of `docs/add-crate.md`). Read there "Rules" 2 and 3, "Mistakes that translating agents make" and "Rust's tests in
   Blood" first. What is different here:
   - Paths are the crate's own: `jiff.civil.Date.new(2027, 1, 1)`, and the service is `<crate>.Rust`.
   - There is no bridge, so nothing can be added to it. If a function isn't there, the test is `missing`, written as if it were.
   - **Is the missing item what the test is about, or only the way to an input?** If it is only the way to an input (a literal such as `1.day()`, a constant, a tuple that Rust converts with `Into`) and the crate has another public function
     for the same value, use that one, with the line `// Differs: <what stands for what>` above the test. If the test is about it, the test is `missing`.
   - Blood's own forms for Rust's syntax are no difference: `a.add_span(b)` for `a + b`, `a.eq(b)` for `a == b`, a loop or a list for an iterator's `map`, `take` and `collect`.
   - An error of a crate is an object that has to be released, so Blood's `?` doesn't take it. `ok(..)?` and `err(..)?` of `tests/imports/jiff/src/support_tests.blood` do it.
   - Examples without an assertion are tests too: they pass if nothing panics.
   - If the error of a function is plain data, the function `fails` with it, and gives no `Result`: `f()?`, and `try f()` where the test looks at the error.
   - `count()` and the like, which are left out only for their form, are a loop over `next`, with a `Differs` line.
   - A value that Blood can't make, such as `Duration::MAX`, is no way to an input: the nearest one that it can make is another test. It is `missing`.
   - A stand-in must be able to fail where Rust's call can: `unsigned_abs()` is none for `Duration::try_from(x)?`. Where a test has two gaps, both stay in it, and the first line names one.
   - A test that can't be written as it is in Rust is written as close as Blood allows, and is `missing`. It is never weakened, shortened or replaced to make it pass.
   - Look a name up in `blood rust <name>` before saying that it is missing. Where the crate has the same thing under another path, the import has the shortest one.

   **Many tests:** one agent for each Rust file, or group of small ones, 100 to 200 tests each. They write files and **run nothing**. They all put their tests into `src/`. Each gets: this section, the version's source, the list of names for its files,
   the output of `blood rust <name>` in a file, the generated Blood source of the import, and the support file.
5. **Sort.** Run `blood check` and repair mistakes of the translation, until what remains is the crate's or the bridge's. Move each test that doesn't compile into `missing/`, a file each, with the feature that stops it in the first line.
   Such a file can use the helpers of the whole package. One that it declares itself needs a name that no other file has: Blood shares functions between all files of a folder, `priv` ones too.
   Then read the error of each in `reasons.txt`, not only its first line: it has to be the feature that the file names. A mistake of the translation looks the same in the ratchet, and stays there for ever.
   Look first for errors that are no gap: syntax, a type that is still open, a literal without a type, `move` or `mut` in the wrong place, `.. is .. in Blood`. They hide what stands behind them.
   Look it up with `just features <word>`. If none fits, add one by the rules in `docs/add-crate.md`, "The list of features". **No issue is created:** nobody has tried to build it.
   A reason of the import leads to the feature. "The first attempt failed" is not a reason.
6. **`just import <name>`.** Look at every test that `fails`, one by one: nearly all are mistakes of the translation. What remains is a bug. It goes into `docs/status.md` with its smallest case, and the test keeps its stage.
7. **Read ten translations** beside their Rust source, or have somebody read them who didn't write them: the same inputs, calls and assertions. If one is unfaithful, read its whole file.
8. **`README.md`:** the version and its features, how many functions are there and how many left out, the table of what is not public-facing, the licence, and the source's address and tag.
9. Run `just import <name>` once more: no file may change. Commit the folder, and `features.toml` if it has changed.

## What to say at the end

- The number of tests in each stage, and how many are not public-facing.
- The five features that block the most tests, with the number for each: `cut -f3 tests/imports/<name>/ratchet.tests | sort | uniq -c | sort -rn | head -5`.
- Bugs that were found, each with its number in `docs/status.md`.
