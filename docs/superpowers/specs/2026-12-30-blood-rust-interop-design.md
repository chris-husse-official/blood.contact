# Blood ↔ Rust interop: design

Status: draft for approval · 2026-12-30

## Intent

Let Blood programs use Rust crates natively. A Rust crate marks the types it exposes; Blood code then
sees those types and their methods as Blood types and methods — with Blood ownership (`linear` for
types with `Drop`, views for borrowed returns), Blood failures for `Result`, and no hand-written glue
on either side.

**Why:** Rust's ecosystem is mature; Blood's is young. The existing route (hand-written C ABI glue,
`extern service`) is too painful to scale. This must be done properly — not a toy — and it must keep
what makes Blood worth using: edit-to-verdict in seconds, including the linkerless `--dev` backend.
("Without `--dev` we might as well just code in Rust.")

## Goals

1. A Rust crate exposes a type with one inert attribute; Blood code uses it with no glue.
   Third-party crates (crates.io, e.g. `regex`) that know nothing about Blood are exposed from the
   consumer's own crate with one line per type — core from the start (owner's ruling).
2. The Blood compiler itself understands Rust imports: type checking, ownership, call lowering.
3. Borrowed returns (`fn name(&self) -> &str`, `-> &T`) are real Blood views tied to their owner:
   no copy, no `std.Unsafe`.
4. Works on native LLVM, the x64 Linux `--dev` backend, wasm32, and wasm32 → C (wasm2c).
5. The everyday loop (`blood test --dev` after a Blood edit) takes seconds. Rust is rebuilt only when
   Rust changes.
6. Every supported Rust pattern is proven by Blood-side property tests that sweep its combinations.
7. Scope keeps growing past the proven base, pattern by pattern, in parallel.

## Non-goals (for now)

- macOS arm64 `--dev`. It gets the shared lowering for free but is not built or verified here
  (owner: "not rocket science to port later if the other two work").
- Rust seeing Blood (Blood types/functions called from Rust). Blood sees Rust first.
- Blood running cargo. The Rust build is a separate command (see Approaches).
- Compiling Rust code to Blood, or binding a third-party crate without anyone choosing which types
  to expose.

## Anti-goals (failure even if it "works")

- A slow default loop: Rust work or WASM work on the path of an ordinary Blood edit.
- Silent fallback: `--dev` quietly using LLVM, a stale view silently misbehaving, an unsupported
  signature silently skipped. Every gap is a compile error or an explicit refusal.
- Unsafe or copies hidden in generated code where the design promises views.
- Three per-backend implementations of Rust calls drifting apart.

## Constraints

- **Blood fork rules** (`blood-fork/AGENTS.md`): code in Blood; zero `std.Unsafe` in `.blood`;
  extend the owning module, never mirror it; one canonical API/flag per concept; canonical caches only
  (`Stage<R>`, `store_v2`); no Python; Rust only outside the Blood tree. The work lives on branch
  `spike-rust-view` of `blood-fork/` (a copy of upstream at `a17279c`, seed compiler v0.0.28).
- **Rust side** needs nightly + `rustc-dev` (rustc's internals); the toolchain is pinned
  (`nightly-2026-02-03` today) and the view records the exact rustc version.
- **Host:** x64 Linux. arm64 can't be tested here.
- **Fork, upstream-ready rules** (owner's ruling): the work stays on the fork. Blood's code rules
  apply to every task (Blood only, zero `std.Unsafe`, extend owners, `blood check` + `blood lint`),
  but the PR-only gates (`blood-dev kaizen --strict`, lint ratchet-diff, eval-gated DX) wait until an
  upstream PR is planned. Rust stays outside the Blood tree (conformance crates live in
  `bloody-rust`).
- **Rust's calling convention is unstable**; correctness comes from reading rustc's own answer for the
  pinned version, never from guessing.

## Approaches considered

**How the two compilers connect** (owner chose 1):

1. **View file as the contract — chosen.** `blood-rustc` (a rustc driver) builds the crate and writes
   the static library plus `<crate>.bview.json`. The Blood compiler reads the view as a package input.
   Blood never runs cargo, so Blood-only edits never touch Rust; a view whose crate hash doesn't match
   the library is refused. Two commands when Rust changes.
2. Blood drives Rust: `blood build` runs `blood-rustc`, cached by hash. One command, never stale, but
   ties Blood to cargo and nightly and puts Rust compiles inside Blood's loop. Possible add-on later.
3. One process, compilers query each other live. Ruled out: rustc internals aren't a library Blood can
   call; keeping them in sync would dominate the work.

**How deep the Blood side goes** (owner chose B):

- A: front end only (translate the view to Blood source before parsing). Rejected: borrowed returns
  stay copies through `std.Unsafe`, which Blood's rules forbid.
- **B — chosen:** the compiler has a native "Rust import": checker, ownership, and call lowering.

**Where Rust calls are lowered** (proposal, owner agreed to "lower once"): in the shared middle, into
the existing foreign-call form (`compiler/check/foreign*` → `foreign_signature`), which every backend
(LLVM, x64 `--dev`, arm64 `--dev`) already lowers. Rejected: a Rust lowering per backend (three
implementations, drift).

**Panics:** caught at the boundary, turned into a Blood trap (owner agreed). The driver generates the
catching wrapper; on wasm32 Rust aborts (`unreachable`), which is already a trap.

## The design

### 1. Rust side: `blood-rustc` (repo: `bloody-rust/driver`)

A rustc driver used as `RUSTC_WORKSPACE_WRAPPER`, built from the spike (`spike2/driver`):

- **Marking:** `#[cfg_attr(blood, blood::visible)]` on a type. Inert in a normal build (stable Rust
  still builds the crate). The driver passes `--cfg blood` and registers the `blood` tool attribute.
- **Exposing third-party types:** in the consumer's crate,
  `#[cfg_attr(blood, blood::expose)] pub use regex::Regex;` exposes a type from another crate.
  `blood::expose(methods = [new, is_match, find])` limits it to a list; a listed method that can't
  cross is a compile error. Without a list, every public method that can cross is exposed and the
  rest are recorded in the view as skipped and printed by `cargo blood build` (the consumer can't add
  `blood::skip` to someone else's crate). Exposed types follow the same mapping as marked ones.
- **Every exported function gets a generated local wrapper** (Rust ABI, non-generic, exported). The
  wrapper is also the panic catcher, and it is what makes third-party methods callable at all: their
  `#[inline]` and generic methods have no symbol of their own, but a local wrapper instantiates them.
  The view therefore always names wrapper symbols.
- **Pass 1 (analysis):** for each marked type and its public inherent methods: check the subset
  (compile error naming the item and the type that can't cross), then collect from rustc: layouts
  (size, align, field offsets, enum tag encoding incl. niches), per-function calling convention
  (`fn_abi_of_instance`), symbol names, drop glue, lifetimes linking returns to parameters, `Send`/
  `Sync`/`Copy`, and the target.
- **Pass 2 (build):** same compile plus generated Rust-ABI items: drop shim per `Drop` type and a
  panic-catching wrapper per exported function (calls the real method inside `catch_unwind`, reports a
  panic through an out flag the Blood side turns into a trap). Visible functions are kept in the
  staticlib by overriding the `reachable_non_generics` query (proven in the spike).
- **One library per Blood program:** all exported crates are built in one cargo invocation into one
  staticlib, so Rust's `std` appears once. Shared helpers live in a base crate (`blood-rs`).
- **Allocator:** native uses libc `malloc` on both sides already; on wasm32 the base crate's
  `#[global_allocator]` calls Blood's `blood_alloc`/`blood_free`.
- **Command:** `cargo blood build [--target T]` writes `libblood_rust.a` + one `.bview.json` per crate
  into a directory the Blood package points at.
- **Staleness:** the view's hash covers the whole Rust input (every crate in the build, `Cargo.lock`,
  rustc version, target, flags) and is stamped into the library, so a change in any dependency is
  caught.

### 2. The view file (schema v1)

JSON (`schema_version: 1`), one per crate: crate name + hash, rustc version, target triple; types
(kind, `copy`, `drop_symbol`, layout, variants/fields with visibility and Blood-facing types);
functions (owner, name, wrapper symbol, params, result). Each param/result carries the **lowered**
calling convention, not just the mode: the list of machine-level pieces in order (`i8..i64`, `f32`,
`f64`, `ptr`), which piece is a hidden return pointer, sign/zero extension, and alignment — enough
that the Blood side never re-derives Rust's rules. Lifetimes: for a borrowed result, the index of the
parameter it borrows from. The spike's view is the starting point; the schema is defined once in the
driver and once in the Blood reader, with a round-trip test.

### 3. Blood side: the Rust import (repo: `blood-fork`, branch `spike-rust-view`)

- **Declaring it:** the package manifest names the Rust output directory (new `Ffi` field, e.g.
  `rust: RustLink { dir: "rust-out", crates: ["geom"] }`; exact spelling left to the builder, one
  canonical form). The library is linked like any `Ffi` archive; symbols are allowed implicitly.
- **Reading it:** the driver layer loads each view through the canonical store (`store_v2`), so an
  unchanged view costs nothing on the next run; changes invalidate dependents like a source edit.
  A view/library hash mismatch is a refusal naming the command to rerun.
- **Names:** a crate becomes a namespace (`geom.Polygon`, `geom.Point.midpoint`). Rust types are
  first-class Blood types to resolve/check — not generated source text.
- **Types:**
  - plain-data structs/enums whose fields are all visible → Blood structs/enums with rustc's layout;
  - types with `Drop` → `linear` Blood types, released by a generated `T.release(move x)` (also usable
    with `defer`), stored by value in Blood memory (no boxing);
  - other non-`Copy` types → affine (move/borrow only);
  - private fields stay opaque bytes.
- **Signatures:** `&T` → read borrow, `&mut T` → `mut`, `T` by value → `move` (or copy), `&str`/`&[T]`
  → `str`/`[T]` borrows with no copy, `Result<T, E>` → `-> T fails { E }`, `Option<T>` → `Option<T>`,
  `()` → unit. Static methods → `T.f(...)`.
- **Borrowed returns:** a result that borrows from parameter *k* becomes a Blood view whose origin is
  that argument (`from { k }`), enforced by the existing ownership checker (`compiler/own`).
- **Lowering:** each Rust call is expanded once into the existing foreign-call form: arguments split
  into the view's machine-level pieces, hidden return pointer to a Blood-owned slot, result decoded
  from rustc's layout (including niche-packed enums), panic flag checked → trap. Backends see ordinary
  foreign calls. Pieces the foreign form can't express (128-bit integers, unusual stack passing) are a
  compile error until handled.
- **Testability:** each crate also gets a Blood `service` so tests can `provide` a fake, as with
  `extern service` today.

### 4. `--dev` on x64 Linux

Port the arm64 backend's native-input path (provider library with digest-pinned native inputs,
`compiler/emit/dev/image.blood` `DevNativePin`, `compiler/dev_arm64/provision.blood`) to the x64 ELF
provider (`compiler/dev_x64/provider.blood`), and remove the x64 refusal (`dev_has_native`). An
unchanged Rust library is reused across runs via its digest. `BLOOD_DEV_STRICT=1` must pass for every
test in this project — a silent LLVM fallback is a failure.

### 5. Tests

- **Conformance crates** (`bloody-rust/conformance/<pattern>/`): small Rust crates, one per pattern,
  marked `blood::visible`.
- **Combinatorial generator** (written in Blood, in the fork's tooling or `bloody-rust/gen`): for each
  small API feature, emits Rust functions covering the combinations — every scalar type × position ×
  count, structs with every field order/padding, enums with direct and niche tags, nesting — and the
  matching Blood tests. Generated crates are regenerated only when the generator changes.
- **Blood property tests** (`(seed, mut random: std.Tape)`): random values round-trip through Rust
  (echo/transform functions) and are checked against a Blood-side model; failures shrink and give a
  `--replay` token kept as a regression test. `--fuzz` runs at milestones.
- **Negative tests:** each subset refusal and each stale-view refusal has a test that the error fires.
- **Speed tiers:**
  - *default* (`blood test --dev`, x64): the inner loop; must stay within seconds per change;
  - *full native* (`--dev` + LLVM, debug and release, all seeds): before merging a pattern;
  - *milestone* (adds wasm32 via a JS/WASI host and wasm2c → clang → run, plus `--fuzz`): only at the
    milestones below.

### 6. Milestones

- **M0 — base:** repo, `blood-rustc` hardened from the spike, view schema v1 with machine-level pieces
  and lifetimes, panic wrappers, `cargo blood build`, conformance crate for the spike's `geom`.
- **M1 — compiler import on LLVM:** manifest field, store-backed view loading, Rust types/methods in
  resolve/check, lowering into the foreign-call form, `linear`/affine mapping; `geom` tests green. Also the first real third-party crate,
  `tiktoken-rs`, exposed through `blood::expose`, with oracle tests (see §9).
- **M2 — `--dev` x64:** native inputs in the x64 provider; all M1 tests green under
  `BLOOD_DEV_STRICT=1`; timing of the default loop recorded.
- **M3 — borrowed returns as views:** origins from the view's lifetimes; ownership tests incl.
  refusals (view outliving its owner, writing while a view is live)
  Adds `ropey` (borrowed `RopeSlice` views, iterators) with oracle tests..
- **M4 — WASM milestone:** wasm32 + wasm2c tiers green for everything so far.
- **M5 — parallel expansion:** patterns handed to agents (below), each merged when its full native
  tier is green; wasm milestone re-run after each batch. `sqlparser` is the flagship that
  drives the M5 patterns (recursive `Box`ed enums, large data-carrying enums, owned `String`/`Vec`).

### 7. Pattern backlog for M5 (each = conformance crate + generator coverage + property tests)

Owned `String`/`Vec<T>` returns and arguments · `Box<T>` · nested structs/enums and niche-heavy
layouts · `Option<&T>` / `Option<Box<T>>` · tuples · fixed arrays · `char`, `i128`/`u128` · traits
implemented in Rust used from Blood (as Blood services) · Blood closures passed as Rust `impl Fn`/
`&dyn Fn` · `Box<dyn Trait>` handles · chosen generic instances (`#[blood::instance(Vec<Point>)]`) ·
iterators → `std.Iter` · `Send`/`Sync` → `shareable`, use from Blood tasks · Rust panics → traps
(tested per pattern) · async — last, only if the rest holds.

### 8. Parallel work

After M0–M3 prove the base on a few patterns, patterns from the backlog go to parallel agents, each in
its own git worktree of both repos, each owning one pattern end to end (Rust driver support, Blood
mapping, generator coverage, property tests). Merged one at a time after the full native tier passes
on the merged tree. Agents edit in parallel; builds and test runs are serialized where they share the
machine.

## Left to the builder

- Exact manifest field spelling, view JSON key names, module placement within each compiler owner.
- The generator's internal design and how combinations are pruned to keep the default tier fast.
- Which JS/WASI host runs wasm32 tests, and the wasm2c runtime setup.
- Order within the M5 backlog (async last).

## Settled after the builder check (my calls, owner may overrule)

- **Unsupported methods on a marked type:** a hard compile error by default, matching the owner's
  idea of the annotation "triggering compiler errors if the subset can't be fully made visible". To
  keep a method out of Blood knowingly, mark it `#[cfg_attr(blood, blood::skip)]`. Skipped methods
  are listed in the view and `cargo blood build` prints them; nothing is ever dropped silently.
- **Effects:** calling into a Rust crate needs its service (`needs { geom }`), like any native
  `extern service` today: Rust code is trusted native code and Blood signatures stay honest about it.
  `main` and tests `provide` it; dependents get it through `allow_ffi` as today. Fakes for Rust
  services are out of scope for v1 (a fake can't build a value with an opaque Rust layout); the
  service is the effect handle, and faking is a backlog item.
- **Rust in dependency packages:** root package (and its tests) only for now; a dependency package
  that declares Rust crates is refused with a clear message. Aggregation across packages is backlog.
- **Default-loop budget:** under 5 s from a Blood edit to a verdict for one pattern's suite on x64
  `--dev` with a warm cache; M2 records the number and fails above it. Each pattern's default-tier
  tests must keep that budget; extra seeds and combinations go to the full tier.

## Settled calls (made by me, owner may overrule)

- Repos: `bloody-rust` (driver, conformance, generator output, docs) and `blood-fork` (compiler);
  spikes are reference only and are rebuilt, not kept.
- Linear vs affine split by `Drop` (above).
- Crate = Blood namespace.
- Panic wrapper generated by the driver; trap on the Blood side.

## 9. Real crates and oracle testing (owner's ruling: simplest API first, added as the layer grows)

| Order | Crate | Why Blood wants it | What it proves | Lands in |
|---|---|---|---|---|
| 1 | `tiktoken-rs` | BPE tokenizer for LLM work (Blood has `pkg/gguf`, no tokenizer) | third-party exposure, owned `Vec<u32>`/`String` returns, `Result` | M1 |
| 2 | `ropey` | rope text buffer (Helix editor); Blood has none | `Drop` type, `&str` in, borrowed `RopeSlice<'a>` views, iterators | M3 |
| 3 | `sqlparser` | SQL parser (DataFusion); Blood has `pkg/sql` but no parser | recursive `Box`ed enums, hundreds of variants, `Vec`/`Option`/`String`, parse errors | M5 |

**Oracle tests:** each Blood property test sends the same random input down two paths: the crate
used through Blood (system under test) and a small Rust harness function that calls the crate
directly and returns its answer in a simple, already-proven form (the oracle). Any difference is a
bug in the interop layer. Inputs per crate: random Unicode text for `tiktoken-rs` (token ids and
round-trip decode); random edit sequences for `ropey` (text, line/char counts and slices after every
step); random and grammar-built SQL for `sqlparser` (tree shape, printed form, error positions).
Seeds shrink on failure and `--replay` tokens become regression tests; long `--fuzz` runs happen at
milestones.

## 10. Plan-time changes (made while planning, from compiler recon; for owner review)

1. **A fixed wrapper contract replaces per-target calling-convention pieces.** Every exposed
   function already gets a generated wrapper (panics, third-party inline/generic methods). The
   wrapper now also has a fixed shape on every target: scalars by value, slices/`str` as
   `(ptr, len)`, references and non-scalar values by pointer, the result written into a Blood-owned
   buffer, a status byte for panics. So the view no longer carries machine-level pieces, the Blood
   side maps onto existing foreign-call shapes with **no backend changes**, and wasm32 is correct by
   construction instead of by per-target tables. Cost: one pointer indirection for by-value structs.
   Users never see the wrapper; the Blood types and methods are unchanged.
2. **The importer renders Blood items in memory and ingests them as a source unit** through Blood's
   existing overlay path (`drive/qv2/capture.blood`), never written to disk. Recon found no other
   way to inject items without source text; this is the canonical ingestion route and keeps
   invalidation free. What Blood source can't express is added to the compiler where it belongs:
   zero-copy `str` arguments (a std byte view) and borrowed results as views with origins (resolve,
   `check/foreign`, `own/sig/bodiless`). Every generated item goes through the real checker and
   ownership pass, with zero `std.Unsafe`.
3. **Testing stays light** (owner): aimed at API-boundary errors, ≤ 8 seeds in the default tier;
   deep fuzzing later. Speed first: Blood-only changes must verify in seconds.
