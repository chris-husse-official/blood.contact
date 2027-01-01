# Rust crates in Blood

Blood programs use Rust crates as if they were packages of Blood: Rust's types are types of Blood, `Result` is a failure, what borrows in Rust is a view that Blood checks, and nobody writes
glue on the Blood side. A small Rust crate says what it exposes, one line for each type. That works for crates that know nothing of Blood.

The Blood side needs a **fork of the compiler** ([chris-husse/blood-rustc](https://github.com/chris-husse/blood-rustc), branch `spike-rust-view`, on top of `a17279c` of [anomalyco/blood](https://github.com/anomalyco/blood)). Released versions of Blood cannot
read a Rust library. It is the submodule `blood-fork/`.

## An example

The bridge crate, in Rust (`bridge/src/lib.rs`, with `regex` in its `Cargo.toml` and `name = "rx"`):

```rust
#[cfg_attr(blood, blood::expose)]
pub use regex::Regex;

#[cfg_attr(blood, blood::expose)]
pub use regex::Match;

#[cfg_attr(blood, blood::expose)]
pub use regex::Matches;
```

The package, in Blood (`package.blood` and `src/words_tests.blood`):

```text
Package { name: "hello", src: "src", ffi: Ffi { rust: Rust { dir: "rust-out" } } }
```

```text
namespace hello

/// Matches are kept after the iterator and the regex are gone: they borrow from the text alone.
test "matches_outlive_what_found_them" {
    provide { rx.Rust } {
        let re = rx.Regex.new(r"\w+ing\b")?
        let text = "sing while walking home and singing".clone()
        let kept: Vec<rx.Match> = []
        for m in re.find_iter(text) { kept.push(m) }
        re.release()
        assert [m.as_str().clone() for m in kept] == ["sing", "walking", "singing"]
        assert kept[2].start() == 28
    }
}
```

```
cd bridge && /path/to/this/repository/target/release/cargo-blood blood build --out ../rust-out
cd .. && blood test --dev
```

`blood` is the fork's compiler. A program that changes `text` while a match still borrows from it does not compile: ``cannot mutate or move `text` while view `found` borrows it``.
The crate needs `[lints.rust] unexpected_cfgs = { level = "warn", check-cfg = ["cfg(blood)"] }` in its `Cargo.toml`, or rustc warns about `cfg(blood)`.
This test is one of `e2e/regex`, which exposes more of the crate.

## What works

- Objects, borrowed values, iterators, closures in both directions, `async` functions, serde, syntax trees of any size, and Rust's containers with types of Blood in them.
- Used so far: tokio, axum, reqwest, serde with eight formats, regex, ropey, tiktoken-rs, sqlparser, rayon, indexmap, petgraph, dashmap and more, 29 crates.
- `--dev` on x86-64 Linux with an answer in about a second after an edit, LLVM with and without optimization, and wasm32, also as C through wasm2c. Nothing was run on macOS, Windows or arm64.
- Crates are measured by their own tests, translated into Blood: [docs/coverage.md](docs/coverage.md) says how many of them pass. The others are tested with tests of ours.

**[docs/status.md](docs/status.md)** says for each crate what works and what is missing, lists the known bugs, and where to go on.

## Build and test

You need Rust through rustup (the nightly in `rust-toolchain.toml` comes by itself), [just](https://github.com/casey/just), a C compiler, and Blood 0.0.28 in `~/.blood/bin/blood`, which compiles the fork.

```
git submodule update --init   # the compiler, into blood-fork/
just blood      # the compiler and the store of its std library, into logs/
just rust       # the driver, and the Rust libraries of all test packages
just test       # all suites with --dev
just full       # the same with LLVM too
just            # all other recipes
```

`just wasm` also needs the targets `wasm32-wasip1` and `wasm32-unknown-unknown`, node, wabt and clang.

## What is where

| | |
|---|---|
| `driver/` | `blood-rustc`: a driver for rustc that reads the marks, decides what can cross, and writes the wrappers and the view |
| `cargo-blood/` | `cargo blood build`: one static library and its view |
| `conformance/` | the bridge crates of the test packages |
| `e2e/` | the test packages in Blood; `refused*/` are programs that must not compile |
| `indexmap/`, `port/`, `gaps.toml` | a crate's own tests in Blood, the tool that checks them, and what stops the rest |
| `demo/` | a grep and an HTTP server in Blood, next to the same programs in Rust |
| `tools/edits/` | compares `--dev` after random edits with a build from nothing |

- [docs/bridge.md](docs/bridge.md): the marks, how types look in Blood, the calling convention, the safety rules
- [docs/status.md](docs/status.md): what works, what does not, where to go on
- [docs/porting.md](docs/porting.md): how to bring a crate over by its own tests, and [docs/coverage.md](docs/coverage.md) how far that is
- [docs/performance.md](docs/performance.md): what calls cost, and how long an edit takes
- [the design](docs/superpowers/specs/2026-12-30-blood-rust-interop-design.md): why it is made this way

MIT, see [LICENSE](LICENSE). Translated tests keep the licence of their crate.
