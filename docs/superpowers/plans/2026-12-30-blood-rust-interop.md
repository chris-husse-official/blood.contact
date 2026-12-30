# Blood ↔ Rust Interop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Blood programs use Rust crates (own and third-party) natively — Blood types, `linear`/views/`fails`, no hand-written glue — on LLVM, x64 `--dev`, wasm32 and wasm2c, with a seconds-long default loop.

**Architecture:** `blood-rustc` (rustc driver) builds all exposed crates into one staticlib plus one `.bview.json` per crate, generating one wrapper per exposed function that follows a fixed, target-independent *wrapper contract* (below). The Blood compiler's new Rust importer reads each view in the host, renders it into Blood items ingested as an in-memory source unit (never written to disk), and those items use the existing `extern service` → `foreign_signature` → `BirOp.CCall` path, so every backend works unchanged. Compiler extensions add what Blood source can't say yet: zero-copy `str` arguments and borrowed (view) results with origins.

**Tech Stack:** Rust nightly-2026-02-03 + `rustc-dev`; Blood fork (seed v0.0.28); clang 18, `wasm-ld`, `wasm2c` (milestones only), node (WASI host, milestones only).

**Spec:** `docs/superpowers/specs/2026-12-30-blood-rust-interop-design.md` (two plan-time changes are recorded in its §10; read both documents).

## Global Constraints

- Default loop: a Blood-only edit → verdict for one suite on x64 `--dev`, warm cache: **under 5 s**. Any Blood-only iteration slower than a few seconds is a bug to fix, not to wait out. Rust-side rebuilds (driver, crates) may take longer.
- WASM / wasm2c run **only at milestones** (end of M4 and after each M5 batch), never in the default loop.
- Tests target **API-boundary errors** (layouts, decoding, ownership, panics, refusals), not the crates' correctness. Property tests stay light: ≤ 8 seeds in the default tier, a few hundred steps max; deeper fuzzing is later work.
- Blood fork rules (`blood-fork/AGENTS.md`): Blood only, **zero `std.Unsafe` in `.blood`** (including generated items), extend the owning module never mirror it, one canonical form per concept, canonical caches only, `blood check` + `blood lint` on touched paths. PR-only gates (kaizen, ratchet, evals) skipped (owner: fork, upstream-ready rules).
- No Rust inside `blood-fork/`. Fork tests use C fixtures that implement the wrapper contract; real Rust lives in `bloody-rust/`.
- `--dev` must not silently fall back: every `--dev` test in this project runs with `BLOOD_DEV_BACKEND=x64 BLOOD_DEV_STRICT=1`.
- Only the root package (and its tests) may declare Rust crates; a dependency that does is refused.
- Marked type: a public method that can't cross is a compile error unless `#[cfg_attr(blood, blood::skip)]`. `blood::expose(methods = [...])` on a third-party type: listed-but-uncrossable is an error; without a list, uncrossable methods are recorded as skipped and printed.
- Calling a Rust crate needs its service (`needs { <crate> }`); `main`/tests `provide` it.
- Crate order: `tiktoken-rs` (M1) → `ropey` (M3) → `sqlparser` (M5).

## The wrapper contract (fixed; both sides depend on it)

For each exposed function `f` the driver generates, in pass 2:

```
#[no_mangle] pub unsafe extern "C" fn __blood_<crate>__<Owner>__<name>(out: *mut R, <args>) -> u8
```

- Returns `0` = ok, `1` = Rust panicked (caught with `catch_unwind`; `out` untouched). Blood traps on `1`.
- `out` points at a Blood-owned, suitably aligned buffer of `size_of::<R>()` bytes (omitted when `R` is `()` or zero-sized). Blood decodes `R` from bytes using the view's layout (incl. niche-tagged enums).
- Arguments: `bool`/integers/floats by value; `&str`/`&[T]`/`&mut [T]` as `(ptr, len: usize)`; `&T`/`&mut T` as a pointer; `T` by value (non-scalar) as `*const T` read with `ptr::read` (moved in); `self` follows the same rules.
- Drop: `__blood_<crate>__<Type>__drop(p: *mut Type)`. Every symbol starts with `__blood_` (one `Ffi.symbols` glob).
- On wasm32 Rust aborts on panic (`unreachable`), which is already a trap.

## View schema v1 (`<crate>.bview.json`)

`{ schema_version: 1, krate, rustc, target, lib_digest, types: [TypeV], fns: [FnV], skipped: [{item, reason}] }` with
`TypeV { name, kind: "struct"|"enum", copy, drop_symbol?, layout, variants: [{name, fields: [{name, ty, public}]}] }`,
`Layout { size, align, field_offsets, tag?: {offset, size, encoding: {kind: "direct"|"niche", untagged, first, last, start}}, variant_field_offsets }`,
`FnV { owner, name, symbol, params: [{name, ty, layout}], ret: {ty, layout, borrows_from?: <param index>} }`.
`ty` strings use the Blood-facing grammar: scalars (`u8..u64`, `i8..i64`, `f32`, `f64`, `bool`), `str`, `[T]`, `&T`, `&mut T`, `Result<T, E>`, `Option<T>`, `()`, type names. `lib_digest` = BLAKE3 hex of `libblood_rust.a`.

## Review Focus

1. **Stale artifacts** — the Rust lib rebuilt but view not (or vice versa): Blood refuses with a message naming `cargo blood build`. Test in Task 4.
2. **Rust panic mid-call** with Blood values lent to it (`&mut` arg): Blood traps cleanly; no double drop, no half-written `out` decoded. Test in Task 8.
3. **`linear` Rust value on every exit path** (`?`, `catch`, early `return`) is released exactly once — drop counter checked. Test in Task 8.
4. **Unicode and empty inputs** across `&str` (empty string, multi-byte, `\0` inside): passed without copy and without truncation. Test in Task 7.
5. **Zero-sized and Copy-only types** (unit structs, fieldless enums of size 1, `Option<f64>` niche/no-niche): decode correctly with no `out` buffer misuse. Test in Task 5.

---

## M0 — Rust side (repo `bloody-rust`)

### Task 1: Workspace, base crate, `cargo blood build`, wrapper generation

**Files:**
- Create: `Cargo.toml` (workspace), `rust-toolchain.toml` (`nightly-2026-02-03`, components `rustc-dev`, `llvm-tools`)
- Create: `driver/` (crate `blood-rustc`, start from `spike2/driver/src/main.rs`), `driver/src/{main.rs,subset.rs,layout.rs,view.rs,wrappers.rs,export.rs}`
- Create: `cargo-blood/src/main.rs` (binary `cargo-blood`)
- Create: `blood-rs/src/lib.rs` (base crate: wasm global allocator → `blood_alloc`/`blood_free`, `guard` helper used by wrappers)
- Create: `conformance/geom/` (port `spike2/geom`, plus a method that panics: `Polygon::point_or_panic(&self, i: u64) -> Point`)
- Test: `driver/tests/geom.rs`

**Interfaces:**
- Produces: `cargo blood build [--target T] [--out DIR] --crates <path>...` → `DIR/libblood_rust.a` + `DIR/<crate>.bview.json`; exits non-zero with rustc diagnostics on subset errors. Default `DIR` = `rust-out/`.
- Produces: wrapper and drop symbols per the wrapper contract.

- [ ] **Step 1: Write the failing test** `geom_builds_lib_and_wrappers` in `driver/tests/geom.rs`: runs `cargo blood build --out <tmp> --crates conformance/geom`; asserts `<tmp>/libblood_rust.a` exists and `nm` lists `T __blood_geom__Polygon__new`, `T __blood_geom__Point__midpoint`, `T __blood_geom__Polygon__drop`, `T __blood_geom__Stats__drops`.
- [ ] **Step 2: Run** `cargo test -p blood-rustc geom_builds` → FAIL (no `cargo-blood`).
- [ ] **Step 3: Implement** `cargo-blood` (generates a temporary staticlib crate `blood_rust` depending on the listed crates and `blood-rs`, runs cargo with `RUSTC_WORKSPACE_WRAPPER=blood-rustc`, `BLOOD_VIEW_CRATES=<names>`, `BLOOD_VIEW_OUT=DIR`) and the driver's two passes: pass 1 collects, pass 2 injects wrapper items per the contract (parsed from generated text via `rustc_parse`, as the spike's drop shim) and keeps them exported (spike's `reachable_non_generics` override is no longer needed for `#[no_mangle]` items — remove it if so).
- [ ] **Step 4: Run** `cargo test -p blood-rustc geom_builds` → PASS.
- [ ] **Step 5: Commit** `feat(driver): cargo blood build with generated wrappers`.

### Task 2: View schema v1, subset checks, `skip`, `expose`, lifetimes, digest

**Files:**
- Modify: `driver/src/{view.rs,subset.rs,layout.rs}`
- Create: `conformance/expose/` (exposes a type from `conformance/plainlib`, a crate with no Blood attributes, including an `#[inline]` method and a generic method instantiated by the wrapper)
- Create: `conformance/plainlib/`
- Create: `conformance/bad/` (cases that must fail: `Vec<String>` return on a marked type; listed-but-uncrossable `expose` method)
- Test: `driver/tests/view.rs`, `driver/tests/refusals.rs`

**Interfaces:**
- Produces: view JSON exactly per "View schema v1" above (spike keys `krate`, `ty` kept).

- [ ] **Step 1: Write failing tests:**
  - `view_geom_matches_schema`: parses `geom.bview.json` (serde-free: a 40-line hand JSON reader in the test is fine, or `cargo` dev-dependency `serde_json` — dev-only, allowed); asserts `schema_version == 1`, `lib_digest` == BLAKE3 of the lib (dev-dependency `blake3`), `Polygon.new` ret `ty == "Result<Polygon, GeomError>"` with niche tag `start == 9223372036854775808`, `Polygon.name` ret `borrows_from == 0`, `skipped` lists the `#[blood::skip]` method `Polygon::debug_dump`.
  - `expose_plainlib_inline_and_generic`: `expose.bview.json` contains `Counter.bump` (inline) and `Counter.add_twice` (generic, instantiated), and `nm` lists their wrappers.
  - `refuses_uncrossable` (in `refusals.rs`): building `conformance/bad` fails; stderr contains ``Vec<String>` in `Bad::tags` is not visible to Blood`` and ``listed method `chars` of `Other` cannot cross``.
- [ ] **Step 2: Run** `cargo test -p blood-rustc` → the three FAIL.
- [ ] **Step 3: Implement** in the driver: schema fields; `borrows_from` = index of the single input whose region the output reference uses (elided `&self` rule included); `blood::skip`; `blood::expose` on `pub use` items with optional `methods = [...]` (non-local ADTs: methods via `inherent_impls` of the foreign `DefId`); `lib_digest` written by `cargo-blood` after linking (rewrite the views).
- [ ] **Step 4: Run** `cargo test -p blood-rustc` → PASS.
- [ ] **Step 5: Commit** `feat(driver): view schema v1, skip/expose, lifetimes, lib digest`.

## M1 — Blood compiler import on LLVM (repo `blood-fork`, branch `spike-rust-view`)

### Task 3: Fork test fixture: a C "Rust library" for compiler tests

**Files:**
- Create: `compiler/rustimport/fixture/geom.c` (implements the wrapper contract for a subset of `geom`: `Point` midpoint, `Polygon` as a 48-byte struct with `new`/`push`/`len`/`area`/`drop`/`name`, `Result` niche layout identical to rustc's view), `compiler/rustimport/fixture/geom.bview.json` (copied from a real `cargo blood build` of `conformance/geom`, `lib_digest` recomputed by the test helper for the C archive)
- Create: `compiler/rustimport/fixture_tests.blood` (helper `rust_fixture_checkout(view: str, c_source: str) -> TestCheckout` modelled on `drive/test_run/runner_ffi_tests.blood` `FFI_PACKAGE`/`k2_test_checkout`)

**Interfaces:**
- Produces: `rust_fixture_checkout` used by Tasks 4–8 and 10–11.

- [ ] **Step 1:** Write `fixture_tests.blood` test `fixture_c_implements_contract`: a plain `extern service` (no importer) calling `__blood_geom__Point__midpoint` through the fixture returns `(1.0, 2.0)` for `(0,0),(2,4)`.
- [ ] **Step 2:** Run `blood test compiler/rustimport/fixture_tests.blood` → FAIL (files missing).
- [ ] **Step 3:** Write the fixture C and the helper.
- [ ] **Step 4:** Run → PASS, in under 5 s warm.
- [ ] **Step 5:** Commit `test(rustimport): C fixture implementing the wrapper contract`.

### Task 4: Manifest field, link, symbol admission, staleness, root-only

**Files:**
- Modify: `compiler/drive_core/workspace/manifest/parse.blood` (`FfiSpec` :131 gets `rust: Vec<RustCrateSpec>`; `pkg_ffi_value` :813 whitelist :820), `compiler/drive_core/workspace/native_link.blood` (`PkgNativeResolver.resolve_scoped` ~:896 links `<dir>/libblood_rust.a`; `pkg_symbols_gate_inner` :682 admits `__blood_*` for packages with `rust`; `pkg_manifest_hash` :28 folds in each view file)
- Create: `compiler/drive_core/workspace/manifest/rust.blood` (`RustCrateSpec { view: str }`, `pkg_rust_views`, digest check)
- Test: `compiler/drive_core/workspace/manifest_parse_tests.blood`, `compiler/drive_core/workspace/native_link_tests.blood`

**Interfaces:**
- Produces: manifest form `ffi: Ffi { rust: [RustCrate { view: "rust-out/geom.bview.json" }] }` (the library is the `libblood_rust.a` beside the views); `pkg_rust_views(pkg) -> Vec<RustView { path: str, text: str }> fails { WorkspaceFault }`.

- [ ] **Step 1: Failing tests:** `manifest_accepts_rust_crate` (parses, round-trips); `rust_lib_linked_and_symbols_admitted` (resolved `LinkInputs` contain the archive; a `__blood_geom__x` binding passes the gate without listing it in `symbols`); `stale_view_refused` (digest mismatch → fault text contains `rerun \`cargo blood build\``); `dependency_rust_refused` (a dependency package with `rust` → fault `Rust crates may only be declared by the root package`).
- [ ] **Step 2:** Run the two test files → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS.
- [ ] **Step 5:** Commit `feat(manifest): Ffi.rust crates with digest check`.

### Task 5: Importer — render a view into Blood items

**Files:**
- Create: `compiler/rustimport/render.blood` (namespace `blood.rustimport`; start from `spike2/rustview/rustview.blood`, rewritten to the wrapper contract), `compiler/rustimport/view.blood` (schema structs, `@derive(std.Json)`)
- Test: `compiler/rustimport/render_tests.blood`

**Interfaces:**
- Produces: `pub fn render(view_text: str) -> Rendered fails { RustImportFault }`, `pub struct Rendered { source: str, unit_path: str }` (`unit_path` = `"<crate>.rust.blood"`); `pub enum RustImportFault { BadView { at: str }, Unsupported { item: str, why: str } }`.
- Rendered source contents (fixed shapes): namespace `<crate>`; `@repr(C)` plain-data structs; fieldless enums with `T.from_tag`; data enums decoded from bytes; non-`Copy` types as `pub linear struct T { priv raw: RawN }` (with drop) or affine `pub struct` (without); `pub extern service <Crate>` with one op per wrapper (`mut out: RawN` first, args per contract) — the service name is the crate name capitalised (`Geom`); one Blood method per function (`T.name(...)`, `needs { <Crate> }`, `fails { E }` for `Result`, trap via `assert` on status `1`); `T.release(move x)` per drop type. No `std.Unsafe` anywhere.

- [ ] **Step 1: Failing tests** (render the fixture view; assert substrings): `renders_linear_with_release` (`pub linear struct Polygon`, `pub fn Polygon.release(move x: Polygon)`), `renders_result_as_fails` (`pub fn Polygon.new(name: str) -> Polygon needs { Geom } fails { GeomError }`), `renders_zero_sized_and_small` (unit struct `Stats {}`, `Winding.from_tag`, `Option<f64>` decode both encodings — Review Focus 5), `rejects_bad_schema` (`schema_version: 2` → `BadView`), `no_unsafe_in_output` (rendered text lacks `std.Unsafe`).
- [ ] **Step 2:** Run `blood test compiler/rustimport/render_tests.blood` → FAIL.
- [ ] **Step 3:** Implement `render`.
- [ ] **Step 4:** Run → PASS (< 5 s warm).
- [ ] **Step 5:** Commit `feat(rustimport): render views to Blood items`.

### Task 6: Ingest rendered items as an in-memory unit

**Files:**
- Modify: `compiler/drive/qv2/capture.blood` (`query_v2_capture_with_ops` :671: for each `pkg_rust_views` entry, emit `ingest.DeltaOp.Upsert { unit: SourceUnit { path: <pkg>/<unit_path>, batch, text: rendered.source } }`), `compiler/drive_core/workspace/manifest.blood` (`PkgProgram.files` :414 includes the virtual path), `compiler/drive_core/workspace/discovery_cache.blood` (view files are stat-tracked so warm runs see edits)
- Test: `compiler/rustimport/ingest_tests.blood`

**Interfaces:**
- Consumes: `pkg_rust_views` (Task 4), `render` (Task 5), `rust_fixture_checkout` (Task 3).
- Produces: user code in the package can call `geom.Point.midpoint`, `geom.Polygon.new` etc.

- [ ] **Step 1: Failing tests:** `imported_types_resolve_and_run` (fixture checkout whose test calls `Polygon.new("sq")?`, `push`, `len() == 1`, `release`; runs green on LLVM); `view_edit_invalidates` (change the view text in the checkout → the next run re-renders: a renamed method is visible); `diagnostic_points_at_view` (a user call with wrong arity reports a location naming `geom.bview.json`, not a phantom file).
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS; time the warm rerun of `imported_types_resolve_and_run` (record in commit message; must be < 5 s).
- [ ] **Step 5:** Commit `feat(rustimport): ingest rendered Rust imports`.

### Task 7: Zero-copy `str` arguments

**Files:**
- Modify: `std/text.blood` (or the owning std file found via `blood map --sig 'std.text.*'`): add `pub fn std.text.bytes_view(s: str) -> [u8] from { s }` — a view, no copy; if no safe primitive exists, add it in the owner that defines `str` storage.
- Modify: `compiler/rustimport/render.blood` (pass `std.text.bytes_view(name)` instead of copying)
- Test: `std/text_tests.blood` (or sibling), `compiler/rustimport/ingest_tests.blood`

- [ ] **Step 1: Failing tests:** `bytes_view_no_copy` (`@budget(max_heap_allocs: 0)` wrapper around `bytes_view("héllo\u{0}x")`, length 8); `str_args_cross_intact` (fixture echo function returns the byte length and first/last byte for `""`, `"é"`, `"a\u{0}b"` — Review Focus 4).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS.
- [ ] **Step 5:** Commit `feat(std): zero-copy str byte view; rustimport uses it`.

### Task 8: End-to-end `geom` and `tiktoken-rs` on LLVM (repo `bloody-rust`)

**Files:**
- Create: `e2e/geom/package.blood`, `e2e/geom/geom_tests.blood`
- Create: `conformance/tokenize/` (consumer crate: `#[cfg_attr(blood, blood::expose(methods = [encode_ordinary, decode]))] pub use tiktoken_rs::CoreBPE;`, a visible `pub struct Tok;` with `Tok::cl100k() -> CoreBPE`, and oracle `Tok::oracle_encode(text: &str) -> Vec<u32>`)
- Owned `Vec<T: Copy scalar>` returns are needed here and built in this task: the wrapper writes `(ptr, len, cap)` into `out`; the rendered Blood method copies into a Blood `Vec<T>` and calls a generated `__blood_<crate>__vec_<T>__free(ptr, len, cap)`.
- Create: `e2e/tokenize/package.blood`, `e2e/tokenize/tokenize_tests.blood`
- Create: `justfile` with recipes `rust` (`cargo blood build` for all conformance crates into each e2e package's `rust-out/`), `test` (LLVM `blood test` until Task 10 switches it to strict `--dev`), `full` (debug + release), `wasm` (Task 13).

**Interfaces:**
- Consumes: Tasks 1–7.

- [ ] **Step 1: Failing tests** in `e2e/geom/geom_tests.blood`: the spike's three tests ported to imported names; `panic_traps_cleanly` (`point_or_panic(99)` traps; run as an expected-trap test the way Blood tests traps — Review Focus 2); `linear_released_on_all_exits` (`?`, `catch`, early return paths; `Stats.drops()` delta == number of polygons — Review Focus 3); `roundtrip_points` property test (≤ 8 seeds: random `Point`s through `midpoint` vs Blood arithmetic). In `tokenize_tests.blood`: `encode_matches_oracle` property test (≤ 8 seeds, random short Unicode text: `CoreBPE.encode_ordinary` through Blood == `oracle_encode`), `decode_roundtrip`.
- [ ] **Step 2:** `just rust && just test` → FAIL.
- [ ] **Step 3:** Implement the owned-`Vec<scalar>` return pattern in driver (free symbol) and renderer; fix whatever the e2e surfaces.
- [ ] **Step 4:** `just test` → PASS on LLVM (`blood test`, no `--dev` yet); `just full` (debug + release) → PASS.
- [ ] **Step 5:** Commit in both repos `feat: geom and tiktoken-rs end to end on LLVM`.

## M2 — x64 `--dev` with native inputs (repo `blood-fork`)

### Task 9: Native inputs in the x64 dev provider

**Files (change set from recon):**
- Modify: `compiler/emit/dev/image.blood:54` (stop excluding x64 in `dev_package`; refuse `-static`/`-shared`/`-no-pie`/`-s` in x64 args → `proved: false`)
- Modify: `compiler/emit/dev/selection.blood` (delete decline :1291; apply `!package.proved` check :1308 to both backends; `selection_cold` :1172 passes `package` to `selection_publish_x64_provider` :1002, which calls `dev_attach` before `x64_install`)
- Modify: `compiler/emit/dev/x64.blood` (`x64_units` :380: flag `provider_c`, set when `request.source.link_args` non-empty, classifies non-runtime `C:<sym>` as `.Runtime` and adds to `exports`)
- Modify: `compiler/dev_x64/provider.blood` (`ProviderInput.native_pin`; `link_provider` checks `dev_native_pin_holds` before publishing)
- Modify: `compiler/emit/link_proof.blood:925` (allow x64 in `begin_dev`), `compiler/drive/test_run/verdicts.blood:2429` (`.X64 => .Declined`), `compiler/drive/test_run/native_verdict_tests.blood` step 7
- Modify: `compiler/runner/test_exec.blood` / `selected_test_exec.blood` (x64 worker: native-input packages run in a fresh process, mirroring arm64)
- Test: `compiler/emit/dev_x64_tests.blood` (x64 copy of `dev_incremental_tests.blood:1750`), `compiler/rustimport/dev_tests.blood`

- [ ] **Step 1: Failing tests:** `x64_provider_links_static_archive` (`-fPIC` C archive, `LinkInputs{lib_dirs, libs: ["answer","m","dl"], ld_flags: ["-pthread"]}`, `.X64`, `strict: true`; stats summary starts `backend=x64 mode=cold`; no `.declines`; rebuilt archive → new provider id; bad input → `unprovable package link inputs`); `rust_fixture_under_dev_strict` (Task 6's fixture test run with `BLOOD_DEV_BACKEND=x64 BLOOD_DEV_STRICT=1`; `direct_x64_executed > 0`).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement the change set. **Step 4:** Run → PASS.
- [ ] **Step 5:** Commit `feat(dev-x64): native package inputs in the provider`.

### Task 10: Fast-loop gate (repo `bloody-rust`)

**Files:** Modify: `justfile` (recipe `test` = `BLOOD_DEV_BACKEND=x64 BLOOD_DEV_STRICT=1 blood test --dev` over `e2e/*`; recipe `loop-time` touches one `.blood` file in `e2e/geom` and times the rerun).

- [ ] **Step 1:** Run `just test` on `e2e/geom` and `e2e/tokenize` → PASS under strict `--dev` (fix whatever fails; failures here are Task 9 bugs).
- [ ] **Step 2:** Run `just loop-time` three times → each < 5 s; if not, profile with `blood profile`/`BLOOD_DEV_STATS` and fix before continuing (record numbers in `docs/timings.md`).
- [ ] **Step 3:** Commit `test: strict --dev e2e and loop-time gate`.

## M3 — Borrowed results as views

### Task 11: Compiler: foreign ops with borrowed results

**Files:**
- Modify: `compiler/resolve/items_more.blood:461` (accept `from` on extern ops of Rust imports — marked by an `@rust_import` attribute the renderer emits; plain C `extern service` keeps refusing)
- Modify: `compiler/check/foreign.blood` (`foreign_ret_head` :566: new result shape for `@rust_import` ops: the op writes a `(ptr, len)` or pointer into `out`; Blood exposes `view str`, `view [T]`, `view T`); add the matching `CRet`/decode only if existing variants can't express it (prefer: the raw op returns status and fills `out`; the *rendered Blood wrapper* builds the view through a new safe intrinsic `std.ffi.lent_str(out_ptr_len) -> view str from { owner }` defined in the foreign owner — no `std.Unsafe` in user-visible code)
- Modify: `compiler/own/sig/bodiless.blood:267` (`sg_foreign_op` uses `effective_op_from`/`sg_from_path` as `sg_trait_op` does)
- Modify: `compiler/rustimport/render.blood` (emit `from { s }` from `borrows_from`)
- Test: `compiler/rustimport/views_tests.blood` (with `rust_fixture_checkout`), `compiler/own/` probe tests via `compile_probe`

- [ ] **Step 1: Failing tests:** `name_is_view_no_copy` (`p.name()` under `@budget(max_heap_allocs: 0)` equals `"sq"`); `view_cannot_outlive_owner` (releasing `p` while `n = p.name()` is live → refusal code `live_view` or `view_escapes`); `write_blocked_while_view_live` (`p.push(..)` while `n` live → refusal); `plain_extern_from_still_refused`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Run → PASS, also under strict `--dev`.
- [ ] **Step 5:** Commit `feat(rustimport): borrowed Rust results are Blood views`.

### Task 12: `ropey` end to end (repo `bloody-rust`)

**Files:** Create: `conformance/rope/` (exposes `ropey::Rope` and `RopeSlice` with chosen methods: `from_str`, `insert`, `remove`, `len_chars`, `len_lines`, `slice`, `to_string`; oracle fns applying an edit list), `e2e/rope/package.blood`, `e2e/rope/rope_tests.blood`.

- Pattern work in this task: lifetime-carrying value types (`RopeSlice<'a>`) map to Blood view types whose origin is the source argument; `Range<usize>` arguments map to two `u64`s.
- [ ] **Step 1: Failing tests:** `edits_match_oracle` (≤ 8 seeds, ≤ 50 random edits; text/char/line counts equal to the oracle after each step); `slice_is_view` (slice outliving the rope refused); `slice_roundtrip`.
- [ ] **Step 2:** `just rust && just test` → FAIL. **Step 3:** Implement driver + renderer support. **Step 4:** PASS on strict `--dev` and LLVM.
- [ ] **Step 5:** Commit `feat: ropey end to end with slice views`.

## M4 — WASM milestone

### Task 13: wasm32 and wasm2c

**Files:** Modify: `cargo-blood` (`--target wasm32-wasip1`: builds with `blood-rs` allocator), `justfile` (recipe `wasm`: per e2e package `blood build --target wasm32-wasi` a test-runner entry, run with `node --experimental-wasi-unstable-preview1`; then `wasm2c` → `clang` with the wabt runtime → run). Create: `e2e/<pkg>/wasm_main.blood` per package (runs the same checks as its tests, exits non-zero on failure).

- Prerequisite (owner installs): `rustup target add wasm32-wasip1 wasm32-unknown-unknown`. If missing, stop and say so (no fallback).
- [ ] **Step 1:** `just wasm` → expect failures; fix: allocator symbol wiring, `usize`=32-bit decode in the renderer (layouts come from the wasm32 view, so sizes differ — the renderer must use the view's numbers, never hard-coded 8), panic=abort path.
- [ ] **Step 2:** `just wasm` → PASS for `geom`, `tokenize`, `rope` in node and in wasm2c.
- [ ] **Step 3:** Commit `feat: wasm32 and wasm2c milestone green`.

## M5 — Parallel pattern expansion

### Task 14: Expansion protocol and backlog (orchestrated, many agents)

**Process (fixed):**
- One agent per pattern, each in its own git worktree of both repos (`git worktree add`), branch `pattern/<name>`. Agents edit in parallel; Blood test runs follow `concurrency` (one at a time per machine) to protect the 5 s loop.
- Each pattern delivers: driver support, renderer support, a C-fixture test in the fork (fast), a conformance crate + e2e Blood tests in `bloody-rust` (≤ 8 seeds), all green under strict `--dev` and LLVM. Brief template: pattern name, Rust signatures to support, expected Blood mapping, refusal cases.
- Merge: the orchestrator rebases one finished branch at a time onto main of each repo, reruns `just test` + fork tests touched, merges. WASM milestone (`just wasm`) after each batch of merges.
- Backlog, in order (batch 1 = first four in parallel): owned `String`/`Vec<T>` args and returns; `Box<T>` and recursive `Box`ed enums; large data-carrying enums with niches; `Option<&T>`/`Option<Box<T>>`; tuples and fixed arrays; `char`, `i128`/`u128`; Rust traits used as Blood services; Blood closures as `impl Fn`/`&dyn Fn`; `Box<dyn Trait>` handles; chosen generic instances (`#[blood::instance(...)]`); iterators → `std.Iter`; `Send`/`Sync` → `shareable`; fakes for Rust services. `sqlparser` e2e (`conformance/sql`, oracle: parse → printed form and error position for random/grammar SQL, ≤ 8 seeds) lands once the first two batches are in.

- [ ] **Step 1:** Write `docs/patterns/README.md` (brief template + merge checklist above) and one brief per batch-1 pattern.
- [ ] **Step 2:** Dispatch batch 1; merge as they finish; run `just wasm`.
- [ ] **Step 3:** Repeat per batch; add `sqlparser` after batch 2.
