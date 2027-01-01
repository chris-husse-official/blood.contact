# Blood ↔ Rust Interop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Blood programs use Rust crates (own and third-party) natively, with Blood types, `linear`, views and `fails` and no hand-written glue, on LLVM, x64 `--dev`, wasm32 and wasm2c, with a seconds-long default loop.

**Architecture:** `cargo blood build` builds one consumer crate with `blood-rustc` into `libblood_rust.a` plus one view, generating one C-ABI wrapper per exposed function. Rust encodes results into `u64` words; Blood decodes them. Owned Rust objects live in a Blood-owned `std.Box` inside a `linear` Blood type; Rust only gets the address. The Blood compiler renders the view into an in-memory source unit that uses ordinary `extern service` calls, so every backend works unchanged.

**Tech Stack:** Rust nightly-2026-02-03 + `rustc-dev`; Blood fork (seed v0.0.28); clang 18; `wasm-ld`, `wasm2c`, node at milestones only.

**Spec:** `docs/superpowers/specs/2026-12-30-blood-rust-interop-design.md`. The wrapper contract is its §2, the view §3, the type mapping and safety rules §4. They are binding and not repeated here.

**Reference code (local, not committed):** `spike3/blood-owned` is the target shape for owned objects (Blood-owned storage, `&mut`, release); `spike3/ropey` shows everything else on real `ropey` but still boxes in Rust, which is superseded; `spike2/driver` shows the rustc driver. `spike2/rustview` uses the old by-value scheme: do not copy it.

## Global Constraints

- Blood-only edit → verdict for one suite on x64 `--dev`, warm: **under 5 s**. Slower is a bug to fix. Rust-side rebuilds may take longer.
- WASM / wasm2c run only at milestones.
- Tests target boundary errors, not the crates. At most 8 seeds per property test.
- Blood fork rules (`blood-fork/AGENTS.md`): Blood only, **zero `std.Unsafe`** including rendered items, extend the owning module, one form per concept, canonical caches, `blood check` + `blood lint` on touched paths.
- No Rust inside `blood-fork/`; fork tests use C fixtures that follow the wrapper contract.
- Every `--dev` test runs with `BLOOD_DEV_BACKEND=x64 BLOOD_DEV_STRICT=1`.
- No new dependency beyond `tiktoken-rs`, `ropey`, `sqlparser`, dev-dependencies included. BLAKE3 comes from rustc's `rustc_span::SourceFileHash` and Blood's std.
- A failing tool or missing target is reported with its fix, never worked around.

## Review Focus

1. **`&mut` seen as a write:** every rendered `&mut` method lends its storage as `mut`. (Tasks 6, 7)
2. **Stable identity:** a change through `&self` made inside an `Option` payload and a `for` loop is visible afterwards. (Task 7)
3. **Stale artifacts:** library ≠ view, wrong target, Rust source edited since the build. (Task 5)
4. **Exactly one drop** on every exit path (`?`, `catch`, early return), counted per object, not globally. (Task 8)
5. **Panic mid-call** with `&mut` lent: clean trap, `out` never decoded. (Task 8)
6. **Text:** empty, multi-byte and `\0`-containing strings cross intact. (Tasks 7, 8)
7. **Sealed:** raw operations are `priv`; user code calling one is refused. (Task 6)

---

## M0 — Foundations (Task 1 and Tasks 2–3 are independent and may run in parallel)

### Task 1: Native inputs in the x64 dev provider (repo `blood-fork`)

**Files (change set from recon):**
- Modify: `compiler/emit/dev/image.blood:54` (stop excluding x64 in `dev_package`; refuse `-static`/`-shared`/`-no-pie`/`-s` in x64 args → `proved: false`)
- Modify: `compiler/emit/dev/selection.blood` (delete decline :1291; apply `!package.proved` check :1308 to both backends; `selection_cold` :1172 passes `package` to `selection_publish_x64_provider` :1002, which calls `dev_attach` before `x64_install`)
- Modify: `compiler/emit/dev/x64.blood` (`x64_units` :380: flag `provider_c`, set when `request.source.link_args` non-empty, classifies non-runtime `C:<sym>` as `.Runtime` and adds to `exports`)
- Modify: `compiler/dev_x64/provider.blood` (`ProviderInput.native_pin`; `link_provider` checks `dev_native_pin_holds` before publishing)
- Modify: `compiler/emit/link_proof.blood:925` (allow x64 in `begin_dev`), `compiler/drive/test_run/verdicts.blood:2429` (`.X64 => .Declined`), `compiler/drive/test_run/native_verdict_tests.blood` step 7
- Modify: `compiler/runner/test_exec.blood` / `selected_test_exec.blood` (x64 worker: native-input packages run in a fresh process, mirroring arm64)
- Test: `compiler/emit/dev_x64_tests.blood` (x64 copy of `dev_incremental_tests.blood:1750`)

- [ ] **Step 1: Failing tests:** `x64_provider_links_static_archive` (`-fPIC` C archive, `LinkInputs{lib_dirs, libs: ["answer","m","dl"], ld_flags: ["-pthread"]}`, `.X64`, `strict: true`; stats summary starts `backend=x64 mode=cold`; no `.declines`; rebuilt archive → new provider id; bad input → `unprovable package link inputs`); `x64_strict_runs_native_package` (a package with `c_sources` and a prebuilt `-fPIC` archive, run with `BLOOD_DEV_BACKEND=x64 BLOOD_DEV_STRICT=1`; `direct_x64_executed > 0`).
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement the change set. **Step 4:** Run → PASS.
- [ ] **Step 5:** Run the hand-written `spike3/ropey` package under strict `--dev`: a real 22 MB Rust archive, not only a C one. If the provider cannot carry it, **stop and report to the owner**; do not continue to M1.
- [ ] **Step 6:** Commit `feat(dev-x64): native package inputs in the provider`.

### Task 2: Driver, wrappers, `cargo blood build` (repo `bloody-rust`)

**Files:**
- Create: `Cargo.toml` (workspace), `rust-toolchain.toml`
- Create: `driver/src/{main.rs,subset.rs,encode.rs,wrappers.rs,view.rs}` (start from `spike2/driver/src/main.rs`; its calling-convention, niche and export-query code is not needed)
- Create: `cargo-blood/src/main.rs`
- Create: `conformance/geom/` (port `spike2/geom`; set `panic = "abort"` in the workspace root profile (cargo ignores it in a member) to prove the override; replace the global drop counter by a per-object one; add `Polygon::point_or_panic(&self, i: u64) -> Point`, a free function `midpoint`, and `Polygon::touch(&self)` that bumps a `Cell`)
- Test: `driver/tests/geom.rs`

**Interfaces:**
- Produces: `cargo blood build [-p CRATE] [--target T] [--out DIR]` → `DIR/libblood_rust.a` + `DIR/view.bview.json` (default `DIR` = `rust-out/`), written to a temporary directory and renamed into place. Non-zero exit with rustc diagnostics on refusal.
- Produces: wrappers per spec §2.

- [ ] **Step 1: Failing tests:** `geom_builds_lib_and_wrappers` (`nm` lists `__blood_geom__Polygon__new`, `__blood_geom__midpoint`, `__blood_geom__Polygon__drop`); `panic_is_status_2` (a small C program links the library, calls `point_or_panic(99)`, sees `2` and exits normally); `driver_change_rebuilds` (a different driver hash recompiles the crate; the same one does not); `missing_out_dir_is_restored` (delete `DIR`, rebuild → both files are back).
- [ ] **Step 2:** `cargo test -p blood-rustc` → FAIL.
- [ ] **Step 3: Implement.** `cargo-blood` runs `cargo rustc --lib --crate-type staticlib --config 'profile.<p>.panic="unwind"' -- --cfg 'blood_driver="<hash>"'` with `RUSTC_WORKSPACE_WRAPPER=blood-rustc`. The driver writes the view into rustc's `--out-dir`. Wrappers are generated text parsed with `rustc_parse`.
- [ ] **Step 4:** → PASS. **Step 5:** Commit `feat(driver): cargo blood build with word-encoded wrappers`.

### Task 3: View schema v1, subset rules, `skip`, `expose`, lifetimes

**Files:**
- Modify: `driver/src/{view.rs,subset.rs}`
- Create: `conformance/plainlib/` (no Blood marks; one `#[inline]` and one generic method), `conformance/expose/` (exposes `plainlib::Counter`; a free function pins the generic method), `conformance/bad/` (one case per refusal)
- Test: `driver/tests/view.rs`, `driver/tests/refusals.rs`

- [ ] **Step 1: Failing tests:**
  - `view_geom`: `schema_version` 1; `lib_digest` equals the library's BLAKE3; `Polygon.name` borrows from parameter 0; `skipped` lists `Polygon::debug_dump`; source files and `Cargo.lock` are listed with digests. Read with a small hand-written JSON reader in the test.
  - `expose_plainlib`: `Counter.bump` (inline) and the free function have wrappers; the generic method is listed as skipped, reason "generic: expose it through a free function".
  - `refusals`, one per rule, each naming the item and the fix: `Vec<String>` result on a visible type; listed method that cannot cross; lifetime linking two parameters; result borrowing from two parameters; `&'static` object; result borrowing from an inline `Copy` value; `&[T]` of a struct whose Rust layout differs from C (`#[repr(C)]` hint); type aligned above 8.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(driver): view v1, expose/skip, lifetime and layout rules`.

## M1 — The import (repo `blood-fork`)

### Task 4: C fixture following the wrapper contract

**Files:** Create: `compiler/rustimport/fixture/geom.c`, `compiler/rustimport/fixture/view.bview.json` (from a real `conformance/geom` build; the helper recomputes the digest), `compiler/rustimport/fixture_tests.blood` with `rust_fixture_checkout(view: str, c_source: str) -> TestCheckout`, modelled on `drive/test_run/runner_ffi_tests.blood`.

- [ ] **Step 1:** Test `fixture_follows_contract`: a plain `extern service` calls the fixture's `midpoint` and gets the right words. → FAIL.
- [ ] **Step 2:** Write the fixture (objects written into caller-provided slots, words, status byte, an interior counter for `touch`, a per-object drop count). → PASS, under 5 s warm.
- [ ] **Step 3:** Commit `test(rustimport): C fixture for the wrapper contract`.

### Task 5: Manifest field, linking, staleness

**Files:**
- Modify: `compiler/drive_core/workspace/manifest/parse.blood` (`FfiSpec` :131, `pkg_ffi_value` :813, whitelist :820), `compiler/drive_core/workspace/native_link.blood` (`PkgNativeResolver.resolve_scoped` ~:896, `pkg_symbols_gate_inner` :682, `pkg_manifest_hash` :28)
- Create: `compiler/drive_core/workspace/manifest/rust.blood`
- Test: `compiler/drive_core/workspace/{manifest_parse_tests,native_link_tests}.blood`

**Interfaces:** Produces `ffi: Ffi { rust: Rust { dir: "rust-out" } }` and `pkg_rust_view(pkg) -> Option<RustView { path: str, text: str }> fails { WorkspaceFault }`.

- [ ] **Step 1: Failing tests:** `manifest_accepts_rust`; `rust_lib_linked_and_symbols_admitted`; `library_mismatch_refused`, `other_target_refused`, `edited_rust_source_refused` (each message names `cargo blood build`); `missing_rust_out_refused` (same); `dependency_rust_refused`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement; an unchanged library must not be re-hashed on a warm run (reuse the existing file-stat cache). **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(manifest): Ffi.rust with staleness checks`.

### Task 6: Render a view into Blood items

**Files:** Create: `compiler/rustimport/{view,render}.blood`; Test: `compiler/rustimport/render_tests.blood`.

**Interfaces:** Produces `pub fn render(view_text: str) -> Rendered fails { RustImportFault }` with `Rendered { source: str, unit_path: str }` and `RustImportFault { BadView { at: str }, Unsupported { item: str, why: str } }`.

Rendered shape: `spike3/blood-owned/bx.blood` for owned objects, `spike3/ropey/blood/rope.blood` for the rest. All service operations `priv fn`; owned types `pub linear struct T { priv cell: std.Box<RawT> }`, lent as `@ptr t: [RawT]` through `cell.view_of()` and, for `&mut`, `mut cell.view_of_mut()`; borrowed values carry `priv lender: view Owner` and return `from { owner }`; errors are plain or `{ message: str }`.

- [ ] **Step 1: Failing tests:** `renders_storage_and_release`; `renders_mut_as_write` (every `&mut` method contains `mut <self>.cell.view_of_mut()`); `renders_ops_priv`; `renders_result_as_fails`; `renders_plain_enum_option_and_empty`; `renders_message_error`; `renders_lender`; `rejects_bad_schema`; `no_unsafe_in_output`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS. **Step 5:** Commit `feat(rustimport): render views to Blood items`.

### Task 7: Ingest in memory; zero-copy `str` arguments

**Files:**
- Modify: `compiler/drive/qv2/capture.blood` (`query_v2_capture_with_ops` :671, emit `ingest.DeltaOp.Upsert`), `compiler/drive_core/workspace/manifest.blood` (`PkgProgram.files` :414), `compiler/drive_core/workspace/discovery_cache.blood` (view is stat-tracked)
- Modify: the std owner of `str` storage: a safe `str` → `[u8]` view `from { s }`, no copy
- Test: `compiler/rustimport/ingest_tests.blood`, the std file's sibling test

- [ ] **Step 1: Failing tests:** `imported_types_run`; `view_edit_invalidates`; `diagnostic_names_view`; `str_view_no_copy` (`@budget(max_heap_allocs: 0)`); `strings_cross_intact` (`""`, `"é"`, `"a\u{0}b"`); and the safety set: `shared_change_survives_option_and_for`, `clone_refused`, `raw_op_refused`, `worker_call_refused`, `aliased_mut_refused`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS, also under strict `--dev`; warm rerun under 5 s, number in the commit message.
- [ ] **Step 5:** Commit `feat(rustimport): in-memory import`.

### Task 8: `geom` and `tiktoken-rs` end to end (repo `bloody-rust`)

**Files:** Create: `e2e/geom/`, `e2e/tokenize/` (package + tests each), `conformance/tokenize/` (exposes `CoreBPE` with `encode_ordinary`, `decode_bytes`; free functions `cl100k() -> Result<CoreBPE, String>` and `oracle_encode(text: &str) -> Vec<u32>`), `justfile` (`rust`, `test` = strict `--dev`, `full` = `--dev` + LLVM, debug + release, `loop-time`, `wasm`).

- `decode_bytes`, not `decode`: the latter fails with `anyhow::Error`. One separate test covers the message form of such errors.
- [ ] **Step 1: Failing tests:** the three spike tests on imported names; `panic_traps_cleanly`; `one_drop_on_every_exit`; `points_roundtrip`; `encode_matches_oracle`; `decode_roundtrip`; `unknown_token_fails` (typed `DecodeKeyError`); `message_error_text`.
- [ ] **Step 2:** `just rust && just test` → FAIL. **Step 3:** Implement owned `String` / `Vec<scalar>` results in driver and renderer; fix what surfaces. **Step 4:** `just test` and `just full` → PASS.
- [ ] **Step 5:** `just loop-time` three times, each under 5 s; otherwise profile with `blood profile` / `BLOOD_DEV_STATS` and fix. Record in `docs/timings.md`.
- [ ] **Step 6:** Commit in both repos `feat: geom and tiktoken-rs end to end`.

## M2 — Borrowed results

### Task 9: `&str`, `&[T]` and `&T` results as views (repo `blood-fork`)

**Files:**
- Modify: the foreign-call owner (`compiler/check/foreign.blood`, `foreign_ret_head` :566) and `compiler/own/sig/bodiless.blood:267` (model: `sg_trait_op` in `own/sig/trait_ops.blood`): an operation, usable only in rendered import units, that turns a lent (pointer, length) or object address into `view str` / `view [T]` / `view T` `from { owner }`
- Modify: `compiler/rustimport/render.blood`
- Test: `compiler/rustimport/views_tests.blood`

- [ ] **Step 1: Failing tests:** `name_is_view_no_copy` (`@budget(max_heap_allocs: 0)`); `view_blocks_release`; `view_blocks_write`; `view_cannot_escape`; `lend_refused_in_user_code`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. If no safe form fits the checker, stop and report; do not copy instead. **Step 4:** PASS, also strict `--dev`.
- [ ] **Step 5:** Commit `feat(rustimport): lent Rust text and slices are Blood views`.

### Task 10: `ropey` end to end (repo `bloody-rust`)

**Files:** Create: `conformance/rope/` (exposes `Rope` with `from_str`, `insert`, `len_chars`, `len_lines` and `RopeSlice` with `len_chars`; free functions `slice`, `remove`, `text`, `slice_text`; oracle applying an edit list), `e2e/rope/`.

- [ ] **Step 1: Failing tests:** `edits_match_oracle` (≤ 8 seeds, ≤ 50 edits); `slice_roundtrip`; `slice_from_option_payload`; `slice_blocks_edit` and `slice_cannot_escape` (refusals); `bad_range_is_failure`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement borrowed value types in the driver. **Step 4:** `just test`, `just full` → PASS.
- [ ] **Step 5:** Commit `feat: ropey end to end`.

## M3 — WASM milestone

### Task 11: wasm32 and wasm2c

**Files:** Create: `blood-rs/src/lib.rs` (global allocator on `blood_alloc` / `blood_free`), `e2e/<pkg>/wasm_main.blood`; Modify: `cargo-blood` (`--target wasm32-wasip1`), `justfile` (`wasm`: build, run in node, then `wasm2c` → clang → run).

- Prerequisite: `rustup target add wasm32-wasip1 wasm32-unknown-unknown`. If missing, stop and say so.
- [ ] **Step 1:** `just wasm` → FAIL. **Step 2:** Fix allocator wiring, 32-bit pointers in `u64` words, `usize` range check, panic = trap.
- [ ] **Step 3:** PASS for `geom`, `tokenize`, `rope` in node and through wasm2c. Library and view are per target: use a separate output directory.
- [ ] **Step 4:** Commit `feat: wasm32 and wasm2c green`.

## M4 — Parallel expansion

### Task 12: One agent per pattern

- Each agent: own worktree of both repos, branch `pattern/<name>`. Agents edit in parallel; test runs are serialized per machine.
- Each pattern delivers driver support, renderer support, a C-fixture test in the fork, a conformance crate with e2e tests, and its refusal cases, green under strict `--dev` and LLVM.
- The orchestrator merges one branch at a time after rerunning `just test`; `just wasm` after each batch.
- Order: spec §7 backlog. Batch 1: variable-length encoding for nested data; `String`/`Vec` arguments by value; `Option<&T>`; tuples and fixed arrays. `sqlparser` (free function around `parse_sql`; oracle: printed form and error text) after batch 2, starting with a check of Rust recursion against Blood's stack size.

- [ ] **Step 1:** Write `docs/patterns/README.md` (brief template, merge checklist) and batch-1 briefs.
- [ ] **Step 2:** Dispatch, merge, `just wasm`; repeat per batch.
