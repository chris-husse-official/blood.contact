# Import Rust crates directly: design

Status: approved by the owner in the brainstorm · 2027-01-01

## Intent

A Blood user names a Rust crate in `package.blood` and uses it. They write no Rust and no marks, and they run no command besides `blood`.
In the owner's words: "you gotta be able to just point blood at a cargo crate and it needs to just see the types. period".

**Why:** today the user has to write a bridge crate in Rust and run `cargo blood build`. The owner never asked for that and rejects it.

This is about **connecting any crate with what the patched compiler can do today**. It adds no support for anything new: what can't cross
is left out, with its reason.

## Goals

1. Any crate, by name and version or by path. What the bridge can carry is there, under the crate's own names and paths.
2. Nothing is needed besides the patched `blood` and the Rust toolchain. The driver ships with `blood`.
3. Using something that was left out doesn't compile, and the error says what the real obstacle is.
4. One function that can't cross never stops the rest of the crate. Only what the user lists under `require` may fail the build.
5. In this repository, a skill `/import-crate` that adds a crate with its public-facing tests and a ratchet: the state today, which only goes up.

## Non-goals

- New kinds of types or functions in the bridge.
- `async` functions: left out with their reason (`tasks/async-imports.md`).
- Crates in a package that is used as a dependency: refused as today (`tasks/crates-in-libraries.md`, needed before going live).
- Moving the crates that have a handwritten bridge. They and `dir` stay, for our own use; the user documentation doesn't show them.
  The website and the READMEs in `examples/` still show a bridge with its marks. They follow with the release that can run an import
  (`2027-01-01-ci-and-tested-site-design.md`).

## Anti-goals

- Cargo or rustc running on an ordinary Blood edit.
- Anything left out silently.
- `blood` changing the user's Rust installation in any way.
- Advice to an importing user that talks about marks or a bridge crate.
- The import of a crate doing anything with tests, ratchets or coverage. Those exist in this repository only.

## Constraints

- The safety rules of `docs/bridge.md` section 6 and the calling convention hold unchanged.
- No name of a crate in the driver, the compiler or `std`.
- `blood-fork/AGENTS.md`: fork code in Blood, no `unsafe`, one form per concept.
- The driver works with one toolchain: `nightly-2026-02-03` (Rust 1.95). `rustc-dev` is needed to build the driver, not to use it: in the spike
  the finished driver built `lru` with only rustup's minimal profile, about 590 MB.
- Host: Linux on x86-64, as for everything here so far. On another host `blood` says that Rust crates aren't supported there yet. "Ships with `blood`" means
  that the driver lies beside the compiler and works wherever both are put: today the path of the toolchain that built it is compiled in. A release pipeline is not part of this work.
- No test depends on the machine's speed.

## Approaches

**How the API is read and filtered.** The owner chose the first.

| | For | Against |
|---|---|---|
| **The driver does the whole import** | The same code sees the types and decides what crosses, so the two can't disagree | Changes the driver in many places, where it stops with an error today |
| The driver as it is, and a loop around it that removes what was refused | Least work; the prototype did it, in 1 to 5 rounds | Lives on parsing error messages; a new kind of error breaks imports |
| A generator of its own that reads rustdoc's JSON | Independent of the compiler's internals | Works out a second time what the driver knows, and still needs one of the others for what is refused later |

**How the Rust side reaches the machine.** The owner ruled: the driver ships with `blood`, and the toolchain is the user's business.

## What the spike showed

A throwaway copy of the driver (`.cache/spike/`, not committed) read each crate's public API through rustc, wrote the bridge, and removed
what was refused.

| Crate | Functions | Left out |
|---|---|---|
| `jiff` | 982 | 92 |
| `ratatui` | 1056 | 229 |
| `image` | 459 | 312 |
| `indexmap` | 328 | 136 |
| `redb` | 108 | 33, among them every table, so it can store nothing |
| `scraper` | 103 | 38 |
| `url` | 80 | 20 |
| `moka` | 67 | 16 |
| `lru` | 50 | 17 |

`rust_decimal`, `uuid` and `pulldown-cmark` built too. "Left out" counts entries of `skipped`, which misses what the loop had removed before.
A Blood program on the import of `jiff` compiled with the real compiler and printed the right result.

What it taught:

- **The crate's own type names matter.** `ratatui::DefaultTerminal` and `image::RgbImage` are `pub type`s for one form of a generic type
  that can't cross in general. Without them, nothing could draw, and `image` lost about half of its functions.
- **One function can stop a whole library.** `minijinja` has functions that ask for the `TypeId` of a value of Blood, and `told_apart.rs`
  refuses the library.
- **Items that are internal by name** (`__jcore` in `jiff`) are public for the compiler. They are left out.
- **Names collide often:** 9 in `jiff`, 11 in `ratatui`. `roaring` failed on one that the prototype made itself.

**It did not cover:** several crates in one import, namespaces inside a crate, wasm, marks in a local crate, and whether the functions
behave correctly (only `jiff` was called, with a handful of functions). **The plan begins with these.**

## The design

### What the user writes

```
Package { name: "hello", src: "src", entry: "hello.main", ffi: Ffi { rust: Rust { crates: [
    Crate { name: "jiff", version: "0.2" },
    Crate { name: "image", version: "0.25", features: ["png"], require: ["RgbImage"] },
    Crate { name: "mylib", path: "../mylib" },
] } } }
```

The form in the brief, `{ lru: "0.18" }`, is not valid Blood. This one follows `deps`, and it can hold names with a hyphen.

| Field of `Crate` | |
|---|---|
| `name` | as on crates.io. In Blood, `-` becomes `_` |
| `version` or `path` | exactly one of them. `version` means what it means in a `Cargo.toml` |
| `features`, `default_features` | as in a `Cargo.toml`; the default is on |
| `require` | paths within the crate, `"civil.Date"` or `"civil.Date.new"`. One that can't cross, or doesn't exist, fails the build with its reason. A type stands for itself, not for all of its methods |
| `exact` | `exact: ["u64"]`: real instances for these whole numbers, for the crate's generic types. The driver has one list for the whole library, so every crate with `exact` gets the numbers of all of them |

`Rust` has either `crates` or `dir`, never both. `targets` belongs to `dir`: beside `crates` it is refused,
and the message says that the build folder holds the library of each target. Beside `crates` it can have `profile: Profile { lto: "thin", opt_level: 3, codegen_units: 1 }`; what is not named
keeps the default. It counts for all crates of the project. The brief wanted one for each crate, but generic code, as all of `lru`, is compiled in the crate that `blood`
generates, so a setting for `lru` alone would do almost nothing.

`as: "other_name"` gives the crate another name in Blood, for a project that has a package of that name already.

### One version for each project

The owner ruled: a Blood project has one lock for its crates, as a Rust workspace has one `Cargo.lock`, and no crate in two versions.

- A project is what `package.lock` is for: all packages of a checkout. `Cargo.lock` lies beside it.
- **Each crate is imported once for the project.** Packages that name the same crate share it, and its types are the same in both. Today the compiler refuses the
  second package, as it sees two packages of one name (`pkg_add_rust_crates`).
- Each package sees only the crates that it names itself.
- What the packages say about one crate is put together: `features` and `exact` add up, each `require` is checked. Versions that no single version fits,
  two different paths, two different names by `as`, or two different `profile`s are refused, and the error names both packages.
- This is about the crates that a project names. What those need themselves is cargo's business: it may take two incompatible versions of a crate deep
  in the tree, as it does for any Rust program.

### In Blood

```
provide { jiff.Rust } {
    let day = jiff.civil.Date.new(2027, 1, 1)
}
```

- **Each crate is a namespace with one service, `Rust`,** as now.
- **Paths are Rust's.** An item has the shortest public path that leads to it; of two equally short ones, the first by alphabet. Only that
  one path exists in Blood. If somebody uses another path that Rust has, the error names the right one.
- **What a crate re-exports belongs to it,** whole crates too: `ratatui` from 0.30 on is mostly re-exports. If the crate that defines the item is in the list as well, the
  item has that crate's path, and the error for the other path names it.
- **A type of std that the crate's API needs** is at the top level of that crate's namespace, if std has a name for it without parameters: `lru.NonZeroUsize`, `IpAddr`,
  `SystemTime`. It has the methods that can cross. Other forms, as `Arc<K>`, have no name, and what needs them is left out. If several crates need the same one, it is one type,
  under the crate that is first in the list. If the crate has an item of that name already, its module's name goes in front (`IoError` for `std::io::Error`), and if that is
  taken too, the type is left out with that reason.
- **A type of a crate that is not in the list** has no name in Blood. What needs it is left out, and the reason says which crate to add.
  Types of a crate that is in the list are the same types everywhere.

### What is imported

Everything that is public and can be reached, without what is `#[doc(hidden)]` or begins with `__`:

- structs, enums, free functions, and methods, also those of the crate's own traits and of the traits of std that the bridge knows;
- a generic type under its own name, if any type of Blood can stand for its parameters. **Bounds:** those of the type and of its inherent
  `impl`s, as far as they are traits that the bridge knows. `Copy` and `Default` count only if the type itself or all of its constructors ask for them: an `impl<T: Copy>`
  with two more methods would otherwise shut out every text and list. The methods of such an `impl` are left out. What a type gives out (iterators, entries, guards) has the bounds of the type it
  comes from, or a comparison could trap (`docs/add-crate.md`, "All aliases of a family"). A method that asks for more is left out with that
  reason. Parameters with a default, as a hasher, have the default;
- a `pub type` of the crate for one form of a generic type, under that name.

Constants, macros, statics and `async` functions are left out with their reason.

### Leaving out

For an import, the driver stops with an error only if the crate itself doesn't compile, or something in `require` can't cross,
or, on wasm, if a crate brings a `#[global_allocator]` (both sides share one memory there): the error names that crate and says why. Every other
refusal becomes an entry in `skipped`, for types and free functions as well as for methods.

**Functions that stop the whole library** (`told_apart.rs`, `makers.rs`) are found only when everything is compiled. The driver then works out
which imported functions lead there, leaves those out with the reason, and builds again, until the library holds. If it can't tell which one it is, it
leaves out everything that could be it, and never builds a library that fails the check.

**Reasons** name the obstacle in the crate: "`sort_keys` needs keys with an order (`Ord`), and `IndexMap` in Blood asks only for `Hash + Eq`".
They say nothing of marks. The bridges written by hand keep their messages.

**In the compiler,** the reason is the first thing that the error says for a type or a function. For a method, the first line says that there is none of that name, and the
reason follows as the only hint. General advice never stands before it.

### Building

`blood build`, `check`, `test` and `run` of a package with `crates`:

1. **Is it current?** Compared by content: the `crates` list, `Cargo.lock`, the sources of local crates, the driver, the toolchain, the target,
   `BLOOD_CPU` and `RUSTFLAGS`. If all are as before, no tool of Rust is started.
2. **Is the toolchain there?** If not, the build fails and says what to install, as one command that does just that. `blood` never runs it.
   ```
   error: this package uses Rust crates, which needs Rust nightly-2026-02-03
     rustup toolchain install nightly-2026-02-03 --profile minimal
   ```
   It is found through `rustup`, whatever the user's default is. Without `rustup` the message says that first. For a wasm target that is missing, the command adds it.
3. **Cargo runs once for all crates,** on a crate that `blood` generates, always with `--release`. One library, one copy of
   Rust's std, and types that two crates share are one type.
4. **One line for each crate:** `jiff 0.2.18: 982 functions, 92 left out`. `blood rust jiff` prints the full list, each with its reason.

- **Cargo never runs in the project's folder.** It runs in Blood's build folder, on the generated crate. `blood` gives it the project's `Cargo.lock` and
  takes the new one back if it has changed. Cargo writes nothing into the folder of a local crate either.
- **A folder that has a `Cargo.toml` beside `package.blood`** already has a `Cargo.lock`, which belongs to that Rust project: cargo would throw our entries out. The
  build is refused, and the message says to move one of the two into a folder of its own.
- **`Cargo.lock`** is cargo's lock file, for the user to commit. It is made by the first build. Later builds
  keep to it, and change only what a change of `crates` needs.
- Everything else is in Blood's own build folder: no file of ours appears among the user's sources.
- Two builds at once wait for each other. An interrupted one leaves the last good import in place.
- **A crate that doesn't compile** fails the build with cargo's output. If the crate needs a newer Rust than ours, the message says so,
  also when cargo doesn't notice: the nightly calls itself 1.95 and lacks a few things of the final 1.95 (`docs/status.md`, datafusion).
  Where that is not certain, as when a crate from a registry uses something that ours doesn't have, the message says that it may be so.
- **The network** is used only by cargo, and only if something is not there yet.

### Strictness in a local crate

`#[cfg_attr(blood, blood::visible)]` on an item of a crate imported by `path` does what `require` does for it. It is optional. Otherwise `cfg(blood)`
is set for the bridge crate alone, so the driver sees local crates when they are compiled. It works, and has its tests in `driver/tests/imports.rs`.

### `/import-crate <name>`

A skill of this repository, in `.claude/skills/import-crate/`. It records the state today. **It never adds support, and never writes Rust to make a test pass.**

1. Creates `tests/imports/<name>/`, a plain Blood package that names the crate with an exact version.
2. Lists the crate's tests: those in `tests/`, the examples in its documentation, and unit tests that use only its public API. Unit tests of private parts are
   listed as not public-facing, with their number in the crate's `README.md`. Two more groups are only counted there, each with its reason: tests that are
   about Rust itself (`Send`, a macro's syntax, `compile_fail`, `no_run`, `ignore`, another crate, a feature that is not imported), and tests that depend on
   speed or on a `debug_assert!`.
3. Transcribes each to Blood, close to the original, with its name. A test is not weakened to make it pass. What Blood can't say is written as
   close as it can be, and is `missing`.
4. Runs them, writes the ratchet, and says what blocks the most tests.

```
tests/imports/jiff/
  package.blood, Cargo.lock   a project of its own
  README.md            version, where the tests come from, what is not public-facing
  src/                 tests that compile
  missing/<file>/<test>.blood   one test each that doesn't compile yet; the first line is `// missing: <id>`, and the folder names the file in src/ it goes to
  data/                files that the tests read, if there are any
  LICENSE*             the crate's own
  ratchet.tests
```

`ratchet.tests` has one line for each test:

```
civil::date::parse                  passes
span::rounds_to_hours               fails
civil::series::in_a_range           missing  type.std.range.param
```

- **Stages,** from low to high: `missing` (doesn't compile), `fails` (compiles, and the result is wrong or it crashes), `passes`.
- `missing` names the feature in `features.toml` that blocks it. If none fits, one is added there by the rules of `docs/add-crate.md`.
- **`just import <name>`** builds the package, runs the tests, and tries each file in `missing/` by itself. A stage that went down, or a test that is gone,
  is a failure. One that went up is written into the file; a test from `missing/` that compiles now moves to `src/`.
- One failing test, even one that ends the process, doesn't hide the results of the others.
- No gate runs these. `.gitnexusignore` keeps the recorded data out of the code graph.

**The first six:** `jiff`, `moka` (feature `sync`), `image` (`png`, `jpeg`), `scraper`, `ratatui`, `url`. Chosen because people want them and
because together they show many features of Rust. `redb` was replaced by `url`, as no table of it crosses.

### Tests of the import itself

The gates get a small crate of our own, imported by `path`, with the smallest case of each rule above: modules with equal names, a `pub type` for
one form, a generic type with bounds, a function that would stop the library, an item that is left out, a second crate that shares a type with the
first, two packages that name the same crate, and two that ask for versions that don't fit. Error messages are tested as the user sees them. So are `require`, a missing toolchain, and that no tool of Rust runs when nothing has changed (by what is
started, not by time). The gates need no network for it.

### Documents to correct

- `docs/superpowers/specs/2026-12-30-blood-rust-interop-design.md`: goal 1, section 1 ("one consumer crate"), section 5, and the non-goals "Blood running cargo"
  and "Exposing a crate without anyone choosing which types". Where it differs from this page, this page holds.
- `README.md`: the introduction and the example show `crates`.
- `docs/bridge.md`: sections 1, 2, 5 and "Types apart"; `docs/status.md`: "Limits by design"; `docs/add-crate.md`: `/import-crate` is the way for a new crate.

## Done when

1. A new user with `blood` and the toolchain writes a `package.blood` and a Blood file, and uses `jiff`. Nothing else.
2. The six crates are in `tests/imports/`, each with its ratchet, and `just import` holds for each.
3. `minijinja` can be imported, without the functions that stop it today.
4. Two crates in one package share a type, and two packages of a project use the same crate.
5. The gates are green, and nothing in any ratchet has fallen.

## Left to the builder

How the generated crate looks, and whether it exists as text at all; whether a project has one library for all its programs or one for each;
the form of the view for several crates and for namespaces inside one; where in the build
folder things are; how the driver finds the toolchain at run time; the wording of messages, within the rules above.
