# Import Rust crates directly: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Blood package names Rust crates in `package.blood` and uses them, with no Rust, no marks and no command besides `blood`.

**Architecture:** `blood` merges the `crates` of all packages of a project into one request and hands it to `cargo-blood import`, which generates a crate, runs cargo once and
publishes one library with one view for each imported crate. The driver (`blood-rustc`) gets an import mode: it reads the crates' public API through rustc, makes the `pub type`s
in memory that we write by hand today, and leaves out what can't cross instead of stopping. The compiler renders each view as a package of its own, with a namespace for each Rust module.

**Tech stack:** Rust on `nightly-2026-02-03` (`driver/`, `cargo-blood/`, `port/`), Blood (`blood-fork/compiler/`), just.

**Spec:** `docs/superpowers/specs/2027-01-01-import-crates-directly-design.md`. Where the two disagree, the spec wins.

## Global constraints

- No new support in the bridge: what the driver can't carry today is left out, with its reason.
- The safety rules of `docs/bridge.md` section 6 and the calling convention hold unchanged. A library that fails `told_apart` or `makers` is never published.
- No name of a crate or of a test in the driver, the compiler or `std`.
- `blood-fork/AGENTS.md`: code in Blood, no `unsafe`, one form per concept, no new cache beside the canonical ones. The published import is build output, like `rust-out/`.
- No result of a test depends on the machine's speed. That something did not run is shown by what was started, never by time.
- The gates use no network. Crates of others are only in `tests/imports/`, which no gate runs.
- `blood` never changes the user's Rust installation: it prints a command and fails.
- Messages for an import never contain the words `mark`, `expose`, `visible`, `bridge` or `cargo blood build`.
- Bridges written by hand keep their behaviour and their messages. Nothing in any ratchet falls.
- **The fork:** work in the submodule `blood-fork/` on a branch `import-crates`. Commit there first, then the new submodule commit here. Nobody can check out this repository's commit before the fork's branch is
  on its remote, so the fork goes first at the push. `source omc/bin/blood.sh` (no gate: it only builds) checks the submodule out and brings a compiler built from its files as they are, in `$BLOOD_COMPILER` and `$BLOOD_STD_STORE`.
- The spike in `.cache/spike/reader/` may be read, as `driver/src/reader.rs` there. It is not copied as it is.

## Review focus

1. **The first build without a network:** the error says that the crates are not there yet and that a network is needed once, and the next build with one works. (Task 3)
2. **A crate that needs a C library or compiler that is missing:** cargo's own output reaches the user, and the last good import stays. (Task 3)
3. **A project in a folder with a space or a non-ASCII letter in its name,** or a local crate outside the project. (Task 3)
4. **`.blood/` deleted, or `Cargo.lock` edited by hand or by a merge:** the next command builds again and keeps to the lock. (Task 4)
5. **Two `blood` commands at once in one project,** an editor and a terminal: one waits, both succeed. (Task 4)

## Files

| File | What it is for |
|---|---|
| `driver/src/reader.rs` (new) | reads the public API of crates, and decides names, bounds and traits |
| `driver/src/import.rs` (new) | the import mode: request, leaving out, the loop over the whole-library checks |
| `driver/src/reasons.rs` (new) | every reason, in the words for an import and for a bridge |
| `driver/src/{main,marks,subset,told_apart,makers,view,wrappers}.rs`, `driver/src/subset/*.rs` | as the tasks say |
| `cargo-blood/src/import.rs`, `cargo-blood/src/toolchain.rs` (new) | `cargo-blood import`; where the toolchain is |
| `blood-fork/compiler/rustimport/` | view schema 9, namespaces, types of other crates |
| `blood-fork/compiler/drive_core/workspace/manifest/crates.blood` (new) | the field `crates`, merging, packages for the crates |
| `blood-fork/compiler/drive/rust_import.blood` (new) | brings the import up to date before a command; the verb `rust` |
| `rust/imports/` (new) | the project that the gates run |
| `port/src/import.rs` (new) | stages, and the ratchet of `tests/imports/` |
| `.claude/skills/import-crate/SKILL.md` (new) | `/import-crate` |

---

### Task 1: The compiler takes several crates with namespaces inside

Complexity: high

This is the proof that the spec asks for first. Everything else builds on the form of the view that it settles.

**Files:**
- Modify: `blood-fork/compiler/rustimport/view.blood`, `render.blood` and the files beside it that write a type's name
- Modify: `blood-fork/compiler/resolve/privacy.blood` (`privacy_same_home`)
- Modify: `blood-fork/compiler/drive_core/workspace/manifest/rust.blood` (`RUST_VIEW_SCHEMA`), `driver/src/view.rs` (`schema_version`)
- Test: `blood-fork/compiler/rustimport/modules_tests.blood` (new), `render_tests.blood`

**Interfaces — produces:** view schema **9**. It is schema 8 with these additions:
- `name` of a type and `owner` of a function may be a path, `civil.Date`. A free function in a module has `"module": "civil"`, left out at the top level.
- A type of another crate of the same library is `{"kind": "named", "crate": "shapes", "name": "civil.Date"}`. `crate` is left out for the view's own.
- A symbol has `__0` where the path has a dot: `__blood_jiff__civil__0Date__new`. No Rust name starts with a digit, so no two paths give one symbol.
- `skipped` has `item` as a path in Rust's form, `civil::Date::new`, and optionally `"instead": "civil.Date"`, the path in Blood under which the same item is there.

- [x] **Step 1: Write the failing tests** in `modules_tests.blood`, on the C stand-in that `ingest_tests.blood` uses (`import_checkout_with`). The view has the crate `geom` with the types `Point`, `flat.Point` and `flat.deep.Line`:
  - `"two types of one name in two modules"`: `geom.Point.new(1)` and `geom.flat.Point.new(2)` give objects whose `get()` is 1 and 2.
  - `"a module's function takes a type of another module"`: `geom.flat.deep.line(a, b)` with `a: geom.Point`, `b: geom.flat.Point`.
  - `"one service for all modules"`: a function with `needs { geom.Rust }` calls all three.
  - `"a crate takes an object of another one"`: a second view `solid` of the same library, whose `solid.cube(p)` takes a `geom.Point`. Both are released once.
  - `"code of the user can't open an object of a module"`: building or taking apart `geom.flat.Point` in the package `geomapp` is `privacy_violation`.
- [x] **Step 2: Run them.** `cd blood-fork && $BLOOD_COMPILER test -k "modules" compiler/rustimport/modules_tests.blood`. Expected: refused views (`bad view`).
- [x] **Step 3: Render namespaces.** One source for each crate, as now. It starts with `namespace <crate>`, which has the service, the helpers and everything that no user names, then one `namespace <crate>.<module>` for each
  module with its types and functions. A Blood file may have several. Generated code writes every type with its full path.
- [x] **Step 4: Let generated packages reach each other.** `priv` is sealed to a namespace, and the generated code crosses namespaces and crates. In `privacy_same_home`, two definitions are at home with each other if **both** are in packages
  with the trust `.RustImport`. Nobody writes code in such a package, so no user code gains anything; the fifth test holds that.
- [x] **Step 5: Schema 9** in `RUST_VIEW_SCHEMA`, `driver/src/view.rs`, the fixture and the two tests that name 8 (`render_tests.blood`, `ingest_tests.blood`).
- [x] **Step 6: Run** `$BLOOD_COMPILER test compiler/rustimport/`, then `check` and `lint` of `compiler/rustimport/` and `compiler/resolve/`. Expected: all pass, no finding.
- [x] **Step 7: Commit** in the fork (`feat(rustimport): a namespace for each module, and types of other crates`), then here with the driver's line.

**As built:** one `namespace <crate>` block, in which each item of a module is declared by its whole path; a view is beside the library or in `<library dir>/<crate>/view.bview.json`.

If a file can't have these namespaces or the rule of step 4 opens something to user code: one package for each module, `geom` and `geom.flat`, is the other form. The view stays the same. Write down in the commit which one it is.

---

### Task 2: The driver imports crates

Complexity: high

**Files:**
- Create: `driver/src/reader.rs`, `driver/src/import.rs`, `driver/src/reasons.rs`, `driver/tests/imports.rs`
- Modify: `driver/src/main.rs`, `marks.rs`, `subset.rs`, `subset/{elements,returned,data,futures,chosen}.rs`, `told_apart.rs`, `makers.rs`, `view.rs`, `wrappers.rs`

**Interfaces — consumes:** schema 9 (Task 1). **Produces:**
- The mode is on with `--cfg blood_import="<path of request.json>"`. The crate that is compiled has only `extern crate <name> as <as>;` lines.
- `request.json`:
  ```json
  {"target": "x86_64-unknown-linux-gnu", "profile": {},
   "crates": [{"name": "jiff", "as": "jiff", "version": "0.2", "features": [], "default_features": true, "require": ["civil.Date"], "exact": ["u64"]},
              {"name": "mylib", "as": "mylib", "path": "/abs/mylib"}]}
  ```
- Beside the library, one file `<as>.bview.json` for each crate, all with the same `lib_digest`.
- `pub fn read(tcx: TyCtxt<'_>, request: &Request) -> Import` in `reader.rs`; `Import { source: String, items: Vec<Item>, left_out: Vec<Skipped> }`, where `source` is the module with the `pub type`s that `add_module` adds,
  and `Item { crate_: usize, path: String, item: DefId, other_paths: Vec<String> }`.
- `pub fn collect(tcx: TyCtxt<'_>, import: &Import, without: &BTreeMap<String, String>) -> Vec<Crate>` in `import.rs`. `without` has the items that the whole-library checks have ruled out, with their reasons.
- `told_apart::find(tcx) -> Vec<Culprit>` and `makers::find(tcx) -> Vec<Culprit>`, `Culprit { wrappers: Vec<String>, what: String }`. The present `check`s report these as errors for a bridge.

- [x] **Step 1: A helper for the tests** in `driver/tests/imports.rs`: `fn import(crates: &[(&str, &str)], more: &str) -> Imported` writes each crate with `write_crate`, the request and the generated crate, runs `blood-rustc` through cargo, and gives the parsed views,
  `functions(krate) -> Vec<String>` as `civil.Date.new`, `reason(krate, item) -> Option<String>` and `stderr`.
- [x] **Step 2: Write the failing tests.** Each is a crate of a few lines:

  | Test | Crate | Asserts |
  |---|---|---|
  | `all_that_is_public` | a struct, an enum, a free function, one of each in `pub mod a` | `Top.new`, `a.Inner.new`, `a.free` are there, with no mark anywhere |
  | `one_name_in_two_modules` | `map::Iter`, `set::Iter` | both types, different symbols |
  | `the_shortest_path` | `a::b::T` with `pub use a::b::T as T;` at the top, and `z::U`, `y::U` of equal length | `T`, `y.U`; the other paths are in `skipped` with `instead` |
  | `hidden_and_internal` | `#[doc(hidden)] pub struct H`, `pub mod __private` | neither in the view nor in `skipped` |
  | `bounds_of_the_impls` | `Map<K, V>` with `new` in `impl<K, V>`, `insert` in `impl<K: Hash + Eq, V>`, `sort(&mut self) where K: Ord`, and `iter() -> Iter<'_, K, V>` | `K` needs hash and equal, in `Iter` too; `reason("Map::sort")` contains `Ord` |
  | `copy_shuts_nobody_out` | `Cell<T>` with `new`, `swap` in `impl<T>`, `get` in `impl<T: Copy>` | `T` needs nothing; `Cell::get` is left out |
  | `a_name_for_one_form` | `Image<P: Pixel>`, `pub type Rgb = Image<RgbPixel>;` | `Rgb.width` is there, `Image` is left out with `Pixel` in its reason |
  | `types_of_std` | a function that takes `NonZeroUsize`, one that takes `Arc<String>` | `NonZeroUsize.new` is there, the second function is left out |
  | `re_exports_belong_to_the_crate` | crate `front` with `pub use back::Thing; pub use back;` | `front.Thing`; with `back` in the list as well: `back.Thing`, and `front::Thing` has `instead: back.Thing` |
  | `two_crates_share_a_type` | `back::Thing`, `front::take(back::Thing)` | `front`'s function has the type with `"crate": "back"` |
  | `one_refusal_stops_nothing` | functions with `i128`, `impl Pixel`, an `async fn`, a plain struct with a type parameter, beside a good one | exit 0, the good one is there, the others have reasons |
  | `what_has_no_form_in_blood` | a `const`, a `static`, a `macro_rules!` that is exported, an `async fn` | each is in `skipped` with a reason of its own |
  | `exact_numbers` | `Bag<T: Ord>` with `largest`, `exact: ["u64"]` in one crate of two | both crates have the instance for `u64`, as `exact` of a bridge gives it |
  | `required_and_left_out` | `require: ["bad"]`, `["nothing"]`, `["Good"]` | exit 1 naming `bad` and its reason; exit 1 `has no`; exit 0 |
  | `a_function_that_asks_for_the_type` | `fn is_text<T: 'static>(x: T) -> bool { TypeId::of::<T>() == TypeId::of::<String>() }` beside a generic `keep` | `keep` is there, `is_text` is left out, exit 0 |
  | `one_that_keeps_a_maker` | the smallest case of `makers` from `driver/tests/` beside a good function | the same |
  | `required_in_the_crate_itself` | `#[cfg_attr(blood, blood::visible)] pub fn bad(x: i128)` in a crate by `path` | exit 1 naming `bad` |
  | `reasons_are_for_the_user` | all of the above | no reason contains `mark`, `expose`, `visible`, `bridge`, `#[` |

- [x] **Step 3: Run them.** `cargo test --release -p blood-rustc --test imports`. Expected: all fail.
- [x] **Step 4: `reader.rs`.** Walk `module_children` breadth first from each crate in the list, so the first path found is the shortest, and sort the children of equal depth by path. An item whose crate is in the list belongs to that crate, wherever it was found.
  Skip `is_doc_hidden` of the item and of the re-export, and names with `__` at the start. Bounds as the spec says: the type's predicates and those of its inherent `impl`s, of the traits that `erased.rs` knows, without `Copy` and `Default` unless the type or every constructor asks;
  then pass each type's bounds on to the types in its methods' results until nothing changes. Traits: those of std that `traits = [..]` takes today, and the crate's own. A `pub type` with no parameters of its own whose type has some is an item.
  Types of std without parameters, or `NonZero` of a number, that a signature names are items of the first crate in the list that needs them.
- [x] **Step 5: Leave out instead of stopping.** In import mode `Collector::error` for an item, and the refusals of `check_type`, `set_elements`, `exposed_type` and free functions, record the item with its reason. A trait that a type doesn't have for every lifetime is dropped from that type with a reason, and the type stays.
  As one missing type changes what others can do, `import::collect` starts again without what was refused until a round refuses nothing new. It needs no second run of rustc.
- [x] **Step 6: The whole-library checks.** `find` follows the calls backwards from the function that asks or is kept to the exported wrappers, as `makers.rs` does now with `callers`. `main.rs` then repeats the collection and the second run with these items in `without`. If no wrapper leads there,
  as with a table of functions or a drop, all functions of the types named in the instance's arguments are left out, and after that these types. If the same culprit is found again with nothing left to leave out, the import fails with its text. Nothing is written before a run is clean.
- [x] **Step 7: Marks in local crates.** For a crate with `path` in the request, the driver, as `RUSTC_WRAPPER`, adds `--cfg blood` and the `register_tool` attributes and compiles it as plain Rust. `reader.rs` reads `blood::visible` of its items with `get_attrs_by_path` and treats them as in `require`.
  If rustc's metadata doesn't have the attribute: the task's outcome says so, `require` stays as the only way, the test is taken out, and the spec's section "Strictness in a local crate" says that it does not work. Nothing else is built for it.
- [x] **Step 8: `reasons.rs`.** One function for each reason of `subset.rs` and `subset/*.rs` that names a mark today, with `Mode::{Bridge, Import}`. The bridge's words stay byte for byte. For an import, these forms:
  - bound missing: `` needs `K: Ord`, and `Map` asks only for `Hash + Eq` ``
  - generic over a trait of the crate: `` works for any type with the trait `Pixel`, and no type of Blood has it ``
  - a type that is not there: `` needs the type `X`, which is not imported: <its own reason> ``
  - a crate that is not in the list: `` needs the type `X` of the crate `y`: add `y` to `crates` ``
  - no name: `` gives a `Arc<K>`, which has no name in Blood ``
  - async: `` is `async`, which an import can't wait for yet ``
  - asks for the type: `` asks which type it was given, and all types of Blood are one to Rust ``
- [x] **Step 9: Run** `cargo test --release`. Expected: all pass, the old tests unchanged.
- [x] **Step 10: Commit** `feat(driver): import crates as they are, and leave out what can't cross`.

---

### Task 3: `cargo-blood import`

Complexity: medium

**Files:**
- Create: `cargo-blood/src/import.rs`, `cargo-blood/src/toolchain.rs`, `driver/tests/import_command.rs`
- Modify: `cargo-blood/src/main.rs` (`compile`, `cargo`, `lock`, `SYSROOT`), `driver/build.rs`

**Interfaces — consumes:** the driver's mode and `request.json` (Task 2). **As built there:** cargo runs with `BLOOD_IMPORT=<request.json>` and with `blood-rustc` as both `RUSTC_WRAPPER` and `RUSTC_WORKSPACE_WRAPPER`; without the variable, `blood::visible` in
local crates is ignored without a word. `RUSTC` must be set to the toolchain's own `rustc`: cargo otherwise builds crates of the registry with the user's default toolchain (`E0514`). The profile needs `panic = "unwind"`. The driver writes `<as>.bview.json` beside the library, and this task moves them to where the compiler looks, `<as>/view.bview.json`. **Produces:** `cargo-blood import <request.json> --lock <Cargo.lock> --out <DIR> [--offline]`:
- publishes `DIR/current/libblood_rust.a`, `DIR/current/<as>/view.bview.json` for each crate, and `DIR/current/state.json`:
  `{"schema_version": 1, "request": "<BLAKE3 of request.json>", "lock": "<BLAKE3 of Cargo.lock>", "tools": "<BLAKE3 of cargo-blood and blood-rustc>", "cpu": "<BLOOD_CPU>", "rustflags": "<RUSTFLAGS>", "sources": [{"path": "/abs/..", "digest": ".."}], "versions": {"jiff": "0.2.46"}}`.
  `sources` are the files of local crates only. The toolchain needs no field: the driver works with exactly one, which its digest stands for. `--offline` is no part of the request, or it would make an import stale;
- everything else is in `DIR/work/`. It writes `Cargo.lock` at `--lock` only if its content has changed;
- exit 0, 1 (the message is on stderr) or 3 (the toolchain is missing, the message is on stderr);
- prints one line for each crate on stdout: `jiff 0.2.46: 982 functions, 92 left out`.
- `toolchain::find(target: &str) -> Result<PathBuf, String>` gives the sysroot; the `Err` is the message for the user.

- [x] **Step 1: Write the failing tests** in `driver/tests/import_command.rs`, with local crates only:
  - `it_publishes_a_library_and_its_views`; `the_lock_is_kept`: a second run leaves the bytes and the time of `Cargo.lock`.
  - `nothing_is_written_beside_a_local_crate`: `names()` of its folder before and after are equal.
  - `a_folder_with_a_space_and_an_umlaut`: the project in `mein Projekt ä`, the local crate outside of it.
  - `a_crate_that_does_not_compile`: exit 1, stderr has rustc's error, `current/` has the bytes of the run before.
  - `a_build_script_that_fails`: the same, with what the script has written to stderr.
  - `a_crate_for_a_newer_rust`: `rust-version = "1.99"`; and one that uses an unstable library feature: both messages contain `needs a newer Rust than nightly-2026-02-03`.
  - `without_a_network`: `--offline` and a version that isn't there: stderr contains `is not on this machine yet, and a network is needed to get it`.
  - `no_toolchain`: `RUSTUP_HOME` set to an empty folder: exit 3, and stderr is exactly
    ```
    this package uses Rust crates, which needs Rust nightly-2026-02-03
      rustup toolchain install nightly-2026-02-03 --profile minimal
    ```
    For a missing wasm target the command ends with `--target wasm32-wasip1`. Without `rustup` on `PATH` the first line is `this package uses Rust crates, which needs rustup: https://rustup.rs`.
  - `the_profile_reaches_cargo`: `{"lto": "thin", "opt_level": 2, "codegen_units": 1}` is in the generated `Cargo.toml`; with `{}` there is only `panic = "unwind"`.
  - `on_wasm`: the target `wasm32-wasip1` gives a library and views with that target.
- [x] **Step 2: Run them.** `cargo test --release -p blood-rustc --test import_command`. Expected: all fail (`usage`).
- [x] **Step 3: `toolchain.rs`.** `rustup which rustc --toolchain nightly-2026-02-03`, whose sysroot is two folders up. The channel is a constant from `rust-toolchain.toml`, read by `driver/build.rs`. The library of rustc is found at run time: `cargo-blood` sets `LD_LIBRARY_PATH` to `<sysroot>/lib` for the driver.
  `SYSROOT` and the compiled-in path go away for `build` too. It never runs `rustup toolchain install`, and sets `RUSTUP_AUTO_INSTALL=0`, as rustup would install a missing toolchain by itself.
- [x] **Step 4: `import.rs`.** The generated crate has `[lib] crate-type = ["staticlib"]`, a dependency for each crate (`<as> = { package = "<name>", version | path, features, default-features }`), a `[workspace]` of its own and the profile. Use `lock`, `compile`'s flags, `BLOOD_CPU`, and the sources of `sources.rs`.
  The lock goes in before and comes out after. Publish into `DIR/next`, then rename `current` to `old` and `next` to `current`, under the lock of `lock()`.
- [x] **Step 5: Run** `cargo test --release`. Expected: all pass.
- [x] **Step 6: Commit** `feat(cargo-blood): import`.

---

### Task 4: `crates` in `package.blood`

Complexity: high

**Files:**
- Create: `blood-fork/compiler/drive_core/workspace/manifest/crates.blood`, `crates_tests.blood` beside it, `blood-fork/compiler/drive/rust_import.blood`, `rust_import_tests.blood` beside it
- Modify: `manifest/parse.blood` (`pkg_ffi_rust`), `manifest/rust.blood` (`pkg_add_rust_crates`, `pkg_rust_for_target`, `pkg_rust_library`, `pkg_rust_view_paths`), `drive_core/workspace/native_link.blood`, `drive/qv2/rust_crate.blood`, `drive/qv2/import.blood`,
  `drive/session/{execute,prepare_readonly,edit}.blood`, `drive/lsp/handlers.blood`, `drive/cli_parse.blood`, and what the fork's drift tests name for a new verb
- Modify: `justfile` (export `BLOOD_RUST_TOOLS`)

**Interfaces — consumes:** `cargo-blood import` (Task 3), schema 9. **As built there:** `tools` in `state.json` is the BLAKE3 of the bytes of `cargo-blood` followed by those of `blood-rustc`; `cpu` and `rustflags` are the raw variables, `""` if unset; `versions` and the printed lines use the
`as` name; `sources` also has each `.cargo/config.toml` above the build folder and the workspace manifest of a local crate. "left out" does not count entries with `instead`. Cargo's output is on stderr first, and the tool's one-line explanation is last, without a prefix. **Produces:**
- `pub struct RustCrate { name, rename: Option<str>, version: Option<str>, path: Option<str>, features, default_features: bool, require, exact }`, `pub struct RustProfile { lto, opt_level, codegen_units }`, all optional, and `RustSpec.crates: Vec<RustCrate>`, `RustSpec.profile`.
- `pub fn rust_request(found: Vec<PkgFound>, target: Target) -> Option<RustRequest> fails { WorkspaceFault }`: what all packages of the project ask for, as the text of `request.json`.
- `ensure_rust_import` in `rust_import.blood`. As built, it takes a `RustImportReach { All, Offline, Frozen }` and what the import is for, and `rust_request` also takes the project's root. `--frozen` passes `--offline --locked` to `cargo-blood import`.
- The import is in `<root>/.blood/rust/<triple>/current/`. The tools are beside the compiler (`self_image_path()`), or in `BLOOD_RUST_TOOLS`.

- [x] **Step 1: Write the failing tests of the manifest** in `crates_tests.blood`:
  - The example of the spec parses; `Crate { name: "pulldown-cmark", version: "0.13" }` is the package `pulldown_cmark`; `as: "rust_url"` renames.
  - Refused, each with its place: both or neither of `version` and `path`; `crates` with `dir`; `crates` with `targets`, whose message contains `the build folder holds the library of each target`; two entries of one name; a `Cargo.toml` beside `package.blood`, whose message contains `a folder of its own`.
  - Merging: `features` and `exact` of two packages add up, sorted, without doubles. Two versions, `0.2` and `0.2.5`, become the one requirement `0.2, 0.2.5`, which means both to cargo. If the import of such a request fails, the error begins with `app asks for front 0.2, clash asks for front 0.3`, before cargo's own text. Two paths, two `as`, two profiles: refused with both names.
  - A package sees only the crates that it names: the use of another one is `undeclared_dep`, which says to add it to `crates`.
  - A package with `crates` that another one depends on is refused as today (`pkg_rust_dependents`), and its message no longer says `link a Rust library` but `use Rust crates`.
- [x] **Step 2: Write the failing tests of the command** in `rust_import_tests.blood`, with a stand-in for `cargo-blood` in `BLOOD_RUST_TOOLS` that writes down that it was called and publishes the fixture of Task 1:
  - `"nothing has changed"`: after the first `check`, a change of a Blood file and `check`, `test` and `build`: called once in all.
  - `"what makes it stale"`: the list, `Cargo.lock`, a source of a local crate, a deleted `.blood/rust`, the tools, `BLOOD_CPU`, `RUSTFLAGS`: called again after each.
  - `"two commands at once"`: both succeed, and the second doesn't import again what the first has just made.
  - `"a failed import"`: the message of the tool is the command's, its exit code is not 0, and a source that is still current is used again when the change is taken back.
  - `"no tools"`: `this blood has no support for Rust crates: cargo-blood is not beside it`. On a host other than Linux on x86-64: `Rust crates are not supported on this system yet`.
  - `"a read-only store"`: a stale import is refused with `run blood check first`. The language server never starts an import and says the same.
- [x] **Step 3: Run both.** Expected: `Rust has no field 'crates'`.
- [x] **Step 4: Parse and merge** in `crates.blood`. `pkg_ffi_rust` stays the one place that reads `Ffi.rust`.
- [x] **Step 5: Packages for the crates.** One package for each crate of the project, rooted at `.blood/rust/<triple>/current/<as>`, with an edge from each package that names it. The name check of `pkg_add_rust_crates` stays, with the advice `give it another name with as: "..."`.
  A program links `current/libblood_rust.a` if its package names any crate. `rust_view_current` compares `state.json` for these, and `sources` of the view for `dir` as now.
- [x] **Step 6: `ensure_rust_import`** runs before the packages are discovered, in every verb with `StorePolicy.SyncWorkspace` and in `run`. Without `crates` in any manifest it does nothing. It compares every field of `state.json` with what is there now, and starts `cargo-blood import` if one differs. What it prints goes to stderr.
- [x] **Step 7: Errors.** `name_not_imported` and `add_not_imported_hints` put the reason first, before every other hint. An item with `instead` says `` `front.Thing` is `back.Thing` in Blood ``. A test for a type, a method and a free function in `rust_import_tests.blood`: the first line after the code is the reason, and the message has no word of advice about loops or marks.
  An entry of `skipped` can stand for a whole trait, `Words::Iterator`, and names its methods only in its text: an unknown method of a type shows the entries of the traits that could have it, if the text names it.
  The compiler has reasons of its own that say `expose` (`plain_words`, `need_function_name` and others in `rustimport/render.blood`, `elements.blood`): reword them.
  Two names there can clash, found by reading in the review of Task 1: a crate's own `geom.RopeRaw` with the storage name of `geom.Rope` of another crate, and the parameter `x` of `put_end` with a module `x`. A test and a fix for each.
- [x] **Step 8: The verb.** `blood rust` lists the crates, each as the import prints it; `blood rust jiff` lists what was left out, `civil::Date::foo: <reason>`, sorted; an unknown name is an error that lists the known ones. `store_policy: .NoStore`. It brings the import up to date first.
- [x] **Step 9: Run** the tests of `compiler/drive_core/workspace/`, `compiler/rustimport/`, the two new files and `compiler/drive/skill_drift_tests.blood`, then `check` and `lint` of the changed folders. Expected: all pass.
- [x] **Step 10: End to end, once:** a new folder with the spec's example for `jiff`, `$BLOOD_COMPILER build`, run it. Expected: the line `jiff 0.2.46: ...`, and the program prints `2027-01-01`. This needs the network and is no test.
- [x] **Step 11: Commit** in the fork (`feat: Rust crates in package.blood`), then here.

---

### Task 5: The import in the gates

Complexity: medium

**Files:**
- Create: `rust/imports/` with `workspace.blood`, `app/`, `tool/`, `clash/`, `refused/`, and the local crates `crates/front`, `crates/back`; `rust/imports/ratchet.tests`
- Modify: `justfile` (`own`, `rust`, `_suite`, `_refused`, `packages`, `_ratchet`, `wasm`), `port/src/main.rs` if a ratchet needs its path

**Interfaces — consumes:** Tasks 1 to 4.

- [x] **Step 1: The crates.** `back` and `front` have the smallest case of each rule of the spec, which are those of Task 2's table. No dependency from crates.io.
- [x] **Step 2: The tests.** `app` names `front` and `back`, `tool` names `back` alone with one feature more. Blood tests, one for each rule, call what was imported and compare results, among them: an object of `back` given to `front`, a map with texts and with numbers as keys, `front.Rgb`, a container with objects that are ended once, and the feature that `tool` asks for.
  In `refused`, each line with `// refused: <code>` uses something that was left out, and `refused/messages.txt` has the whole text that `blood check` says for a type, a method, a function, another path and a missing crate. `clash` asks for a version that doesn't fit `app`'s and has its message in the same way; it is a project of its own.
- [x] **Step 3: Into the gates.** `just rust` imports for `rust/imports`, `just test` runs its suites on x64 and `full` in the other modes, `_refused` compares the codes and the texts, `_ratchet` has its ratchet. The recipes give `BLOOD_RUST_TOOLS`. `just wasm` builds and runs `app`'s tests for `wasm32-wasip1`.
- [x] **Step 4: Run** `just _suite imports x64 rust`, `just _refused rust/imports/refused`, `just wasm`. Expected: all pass, every function by the x64 backend.
- [x] **Step 5: By hand, once:** import `minijinja = "2"` in a scratch folder under `.cache/`. Expected: it builds, and `blood rust minijinja` names the functions that ask for a type. If another function stops the library, its smallest case goes into `back` and the cause is mended in `driver/src/import.rs`.
- [x] **Step 6: Commit** `test: the import of crates in the gates`.

---

### Task 6: `/import-crate`, and `jiff` as the first

Complexity: medium

Conducted by the main session.

`jiff` is the pilot: what it teaches goes into the skill before Task 7 begins.

**Files:**
- Create: `port/src/import.rs`, `.claude/skills/import-crate/SKILL.md`, `tests/imports/jiff/`
- Modify: `port/src/main.rs`, `justfile` (recipe `import crate`), `omc/config.yaml` (`product`: add `tests/**`), `features.toml` where a test needs a feature that isn't there

**Interfaces — produces:** `port import <dir> <compiler> <work>`, and `just import <name>`, which calls it for `tests/imports/<name>`. `ratchet.tests` has lines `<name>\t<stage>[\t<feature>]`, sorted, with `enum Stage { Missing, Fails, Passes }` in this order.

- [x] **Step 1: Write the failing tests** in `port/src/import.rs` for `fn judge(before: &Ratchet, now: &[(String, Stage)], features: &BTreeSet<String>) -> Result<Ratchet, Vec<String>>`:
  - `it_only_goes_up`: `fails` to `passes` is written; `passes` to `fails`, `fails` to `missing`, and a test that is gone are errors that name the test and both stages, and the file stays.
  - `a_missing_test_has_a_feature`: `missing` without one, or with an id that `features.toml` doesn't have, is an error. A feature that is `yes` is an error as well: `says that it works`.
  - `a_new_test_is_added`; `two_tests_of_one_name_are_refused`, also if one is in `src/` and one in `missing/`.
- [x] **Step 2: `port import`.** Build the package, run `blood test --dev --all-errors` and read the result of each test. If the run ends without a result for some, run each of these by itself (`-k <name> --exact`): one that ends the process is `fails`. Check each file in `missing/` in a copy of the package under `<work>` that has the import, the `support_tests.blood` and that
  file alone, as a name that doesn't exist refuses a whole package (`port/src/pending.rs` has the frame). One that compiles is moved to `src/` and run. Eight at a time. A new test in `missing/` gets its feature from a first line `// missing: <id>`, which stays the source of it.
- [x] **Step 3: The skill.** `SKILL.md` with the steps of the spec's section "`/import-crate <name>`", the layout, the rules for translating from `docs/add-crate.md` by link (table, "Faithful", "Mistakes that translating agents make"), and these, which are different from a port:
  - It writes no Rust, changes nothing in the driver or the compiler, and adds no support. What looks like a bug goes into `docs/status.md` with its smallest case.
  - The version is the newest that the import can build, written as `"=1.2.0"`.
  - `cargo test -- --list` of the crate's own source, and its doc tests, give the names. Each public-facing test is in `src/` or `missing/` under that name. What is not public-facing is counted in `README.md` by file, with the private item that it calls.
  - For many tests, agents translate one file of the crate each and run nothing; then one run sorts them.
  - It ends with the table of stages and the five features that block the most tests.
- [x] **Step 4: `jiff`,** by following the skill to the letter. What is unclear in the skill is mended in the skill.
- [x] **Step 5: Run** `cargo test --release -p port`, then `just import jiff` twice. Expected: both pass, and the second changes no file.
- [x] **Step 6: Commit** `feat: /import-crate, and jiff as it is today`.

---

### Task 7: `moka`, `image`, `scraper`, `ratatui`, `url`

Complexity: medium

Conducted by the main session.

**Files:** Create `tests/imports/{moka,image,scraper,ratatui,url}/`. Modify `features.toml`, `docs/status.md` for bugs that are found.

- [x] **Step 1: The packages,** each with its exact version and features: `moka` with `sync`, `image` with `png` and `jpeg` and without default features. `blood build` of each, and `blood rust <name>` into its `README.md` as numbers.
- [x] **Step 2: The lists** of each crate's public-facing tests, by the skill.
- [x] **Step 3: Translate.** Agents that only edit, one for each file or group of files of a crate, none of which builds or tests. They share nothing but `support_tests.blood`, which is written first.
- [x] **Step 4: Run and sort,** one crate after the other: `just import <name>`, twice, the second time without a change of any file. A mistake in the translation is mended, everything else gets its stage. A test that is `fails` because the import gives a wrong result is a bug of the bridge: its smallest case goes to `docs/status.md`.
- [x] **Step 5: Read a sample,** ten tests of each crate beside their Rust source, by an agent that hasn't translated them. An unfaithful one means that its whole file is read.
- [x] **Step 6: Commit** each crate by itself, `test(imports): <name> as it is today`.

---

### Task 8: The documents

Complexity: simple

**Files:** Modify `README.md`, `docs/bridge.md`, `docs/status.md`, `docs/add-crate.md`, `omc/AGENTS.md`, `docs/superpowers/specs/2026-12-30-blood-rust-interop-design.md`

- [x] **Step 1: `README.md`:** the introduction and the example show `crates` and nothing of a bridge. The layout has `tests/imports/`. What the user needs: `blood`, and the one `rustup` command.
- [x] **Step 2: `docs/bridge.md`:** section 1 has the import first and the bridge by hand as what we use ourselves; section 2 says that its marks are for that; section 5 has schema 9 and `state.json`; "Types apart" says that an import leaves the function out.
- [x] **Step 3: `docs/status.md`:** the limits by design, the six crates with their numbers from `ratchet.tests`, `just import` in the table of commands, and bug 28 (`Place`) as far as it is different for an import. Also the three small disagreements that exist today: types without a size, the number of crates, `NonZero`.
- [x] **Step 4: `docs/add-crate.md`:** `/import-crate` is the way for a new crate; a bridge by hand is for the crates that have one.
- [x] **Step 5: The old spec:** a note at goal 1, section 1, section 5 and the non-goals "Blood running cargo" and "Exposing a crate without anyone choosing which types" that the new spec holds there, and the changed text. Its banner says schema 9.
- [x] **Step 6: `omc/AGENTS.md`:** `tests/imports/` and `just import <name>`: in no gate, run when somebody works on that crate or changes the import.
- [x] **Step 7: Check** that every command in the changed pages exists (`just --list`, `blood --help`) and every link leads somewhere. **Commit** `docs: crates are imported, not bridged`.
