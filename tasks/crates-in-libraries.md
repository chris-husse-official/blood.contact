# Blood libraries that use Rust crates

**Needed before going live** (ruled by the owner on 2027-01-01, in the brainstorm of `import-crates-directly`).

## Why

A package that is used as a dependency may not bring Rust: only the package that is built can name `crates`. So nobody can publish a
Blood library on top of a Rust crate: a program that depends on it is refused.

`import-crates-directly` leaves this out to stay small. Its manifest and lock file have to allow this later, without a change to what
users have written by then.

## What the owner wants

A Blood library names crates in its `package.blood`, as a program does. A program that depends on the library builds and runs, and its
author does nothing for the Rust in it.

## To be solved

- **One cargo resolution for the whole program:** the crates of all packages together, so that a crate used by two packages is one copy,
  and its types are the same types in both.
- **One version of each crate, one lock** (ruled by the owner on 2027-01-01): what the program and its libraries name has one version, as within a
  project. If no version fits all, the build is refused, and the error names who asks for what. What the crates need themselves is cargo's business.
- **Features add up:** a feature that one package asks for is on for all.
- **The lock file** of the program covers the crates of its dependencies. What a library's own lock means then has to be said.
- **Profile, `exact` and `require` of a dependency:** which of them count, and who wins, when the program says something else.
- **Trust:** a dependency that names a crate runs that crate's build script on the user's machine. Blood's packages say what they need by
  grants, so this may have to be granted too.

## Where it is refused today

In `blood-fork/compiler/drive_core/workspace/manifest/rust.blood`: `pkg_rust_dependents` and `rust_in_dependency` (a dependency that links
Rust), and `pkg_add_rust_crates` (a fetched package). `docs/status.md` lists it under "Limits by design", and the spec
`docs/superpowers/specs/2026-12-30-blood-rust-interop-design.md` under its non-goals: both have to be corrected.

## Done when

A test program uses two Blood libraries that both use one crate, passes a value of that crate from one to the other, and its author has
written no Rust and run no command besides `blood build`.
