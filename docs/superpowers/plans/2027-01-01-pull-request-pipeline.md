# Pull Request Pipeline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every pull request runs `check`, `verify` and each crate's suite in jobs of their own on GitHub, and merges only if all are green.

**Architecture:** One job builds the fork's compiler once for each commit of `blood-fork/` and hands it on. A second job lists the work from the repository itself. A matrix runs it, and one last job sums it up. All commands are those of the `justfile` and `omc/bin/`, so each job can be repeated on any machine.

**Tech Stack:** GitHub Actions, bash, Python 3 standard library (`unittest`), just.

**Spec:** `docs/superpowers/specs/2027-01-01-ci-and-tested-site-design.md`. This plan is its Order steps 1 and 2. Steps 3 and 4, the website, get a plan of their own once this one is merged.

## Global Constraints

- Triggers are `pull_request` and `push` to `main`; never `pull_request_target`. `permissions: contents: read`. No secrets. `persist-credentials: false` on every checkout.
- Every action is pinned to a full commit, with the version in a comment. Known: `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7`, `actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7`, `actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8`, `actions/cache@caa296126883cff596d87d8935842f9db880ef25 # v5`.
- Programs that are downloaded are checked by sha256: just 1.59.0 `just-1.59.0-x86_64-unknown-linux-musl.tar.gz` `409044617b6f06517c1035e55ca38c8c856ff8b650e41bc2aa1ef82d5903a23e`; wabt 1.0.42 `wabt-1.0.42-linux-x64.tar.gz` `84895407a6bbb80e918f33b16b2fb2206021c150b6bc9ff6f761263a745ab131`.
- No job is skipped, retried or allowed to fail. `fail-fast: false`.
- No list of crates or parts is written by hand in a workflow.
- Downloads of crates are not cached. Only the compiler pair is, by the commit of `blood-fork/`.
- No test is weakened or removed. No test depends on the speed of the machine (`omc/AGENTS.md`).
- Runner: `ubuntu-24.04`, 4 cores, 16 GB.
- This machine is shared and busy: no agent runs `just check`, `just verify` or a whole crate suite here. The pipeline is where they run. Small local checks only, one at a time.
- The shell has `BLOOD_STD_STORE` set to another checkout's store: unset it, or set it together with `BLOOD_COMPILER`.
- Texts, comments and names in plain, short English, like the files around them. Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. Implementers never push.

## Review Focus

1. A matrix job that is cancelled or skipped: `all green` must be red, not skipped and so counted as passed.
2. A crate folder that exists but is not listed, or an empty list: the run must fail, not test less in silence.
3. A commit of `blood-fork/` that nobody has pushed: the message names the commit and says to push it.
4. A suite that passes and writes a tracked file (`ratchet.tests`): the job must fail and show the difference.
5. A compiler pair from the cache that is incomplete, after a build that was stopped: it must never be used.

---

### Task 1: The live page links what it shows

**Files:**
- Modify: `landing_page/app/ex_hero.blood`, `landing_page/builder/main.blood`, `landing_page/build.sh`, `landing_page/test/page.mjs`, `landing_page/README.md`, `landing_page/css/50-contact.css`
- Delete: `landing_page/example/`, `landing_page/walk.sh`

**Interfaces:**
- Produces: a site of `index.html`, `feature-map.html` and `404.html`. `Shown`, `import_band`, `tutorial_page`, `tutorial_bands`, `not_released`, `step`, `code_block` and `FILE_TABS` are gone from `builder/main.blood`, if nothing else uses them.

- [ ] **Step 1: Write the failing tests** in `landing_page/test/page.mjs`, part `art`, in place of the checks of `#import`:

```js
check("hero: the release is named",!(await js("document.documentElement.outerHTML")).includes("releases/latest"));
check("no code that the release cannot run",!await js("!!document.querySelector('#import')||document.documentElement.outerHTML.includes('tutorial')"));
```

  The checks of the install commands expect `releases/download/v0.0.28-rust.1/install.sh` and `.../install.ps1`. The part `map` loses the checks of `tutorial.html`.
- [ ] **Step 2: Implement.** Both commands and the link `archives` in `ex_hero.blood` name the release: `https://github.com/chris-husse-official/blood-rustc/releases/download/v0.0.28-rust.1/install.sh`, `.../install.ps1`, and `https://github.com/chris-husse-official/blood-rustc/releases/tag/v0.0.28-rust.1`. The tag is one constant, `HERO_RELEASE: str`. The section `#import`, the tutorial page, its links, its styles and `walk.sh` go. `build.sh` no longer needs an official Blood.
- [ ] **Step 3: Build and test.** `bash .cache/ci/site.sh` (it copies the site to a clean checkout of the commit that fits the release, builds and tests it there). Expected: `tests 0: <n> ok` and no line with `FAIL`.
- [ ] **Step 4: Commit** `fix(site): the page links the release that it was tested with, and shows no code that it cannot run`.

### Task 2: The gates say what their parts are

**Files:**
- Modify: `omc/bin/verify`, `justfile` (recipe `ports`), `landing_page/build.sh`
- Move: `landing_page/bridge/` to `landing_page/live-bridge/`
- Create: `.github/ci/test_lists.py`

**Interfaces:**
- Produces: `omc/bin/verify --list` prints one part a line and builds nothing: `kinds 0/8` to `kinds 7/8`, `driver-tests`, `full`, `wasm`, `edits`. `omc/bin/verify --part <words of one line>` builds what that part needs and runs it; an unknown part is an error, exit 2. With no arguments, and with the recipe of a partial run as before, `omc/bin/verify` does what it does today.

- [ ] **Step 1: Write the failing tests** in `.github/ci/test_lists.py` (`unittest`, run from the root with `python3 -I .github/ci/test_lists.py`):
  - `test_parts_are_the_whole`: the names before the first blank in `--list`, without repeats, are exactly the parts that a run without arguments goes through, read from the one array `parts` in `omc/bin/verify`; the shards of `kinds` are `0/8` to `7/8`, each once.
  - `test_unknown_part_is_refused`: `--part nothing` exits 2 and names `nothing`.
  - `test_ports_are_the_folders`: `just ports` prints each `*/bridge/Cargo.toml` folder at the root except `rust`, and each package of `others`, and not `landing_page`.
- [ ] **Step 2: Run them.** Expected: all three fail.
- [ ] **Step 3: Implement.** `omc/bin/verify` has one array `parts=(kinds driver-tests full wasm edits)` and one function `run_part`, which the whole run and `--part` both use; the whole run keeps its order, with `kinds` beside the others and `edits` last, alone. The part `full` is `just full && just _ratchet`. `--part` runs `omc/bin/build` first, except for `kinds`, which only needs `_tools`. `--list` and a refused `--part` come before `requirements` and `blood.sh`.
- [ ] **Step 4: Run the tests.** Expected: `OK`. Also `bash -n omc/bin/verify`.
- [ ] **Step 5: Commit** `build: verify can be run in parts, and ports lists crates only`.

### Task 3: The pipeline

**Files:**
- Create: `.github/workflows/pull-request.yml`, `.github/actions/setup/action.yml`, `.github/ci/jobs.py`, `.github/ci/compiler.sh`, `.github/ci/run.sh`, `.github/ci/all-green.py`
- Test: `.github/ci/test_ci.py`

**Interfaces:**
- Consumes: `omc/bin/verify --list`, `--part`, `just ports`.
- Produces: `jobs.py` prints one JSON array of `{"name": str, "command": str, "wasm": bool}`: `check` with `just check`; `verify: <part>` with `omc/bin/verify --part <part>`; `crate: <name>` with `just port <name>`; `crate: <name>` with `just import <name>` for each folder of `tests/imports/`, if there is one. `wasm` is true for `verify: wasm` alone. `run.sh <command>` runs it and then refuses a changed tree. The check that `main` will require is called exactly `all green`.

- [ ] **Step 1: Write the failing tests** in `.github/ci/test_ci.py`, each in a temporary directory with small stand-ins for the commands:
  - `test_jobs_of_this_repository`: `check`, the parts of `--list`, and one job for each name of `just ports`; names are unique; fewer than 256.
  - `test_no_crates_is_an_error`: `just ports` prints nothing, `jobs.py` exits 1 and says so.
  - `test_imported_crates_have_jobs`: a folder `tests/imports/jiff/package.blood` gives `crate: jiff` with `just import jiff`. A name in both lists is an error that names it.
  - `test_changed_tree_is_refused`: a command that succeeds and changes a tracked file makes `run.sh` exit 1 and print the difference and the file. The submodule and ignored files do not count.
  - `test_failed_command_keeps_its_exit` and prints `To repeat it: <command>`.
  - `test_all_green`: `all-green.py` reads the JSON of `needs` and exits 0 only if each `result` is `success`; `failure`, `cancelled`, `skipped` and an empty object exit 1, each naming the job.
  - `test_workflow_is_safe`: in every file of `.github/workflows/` and `.github/actions/`, each `uses:` that is not local has 40 hex digits, `pull_request_target` does not occur, and no `continue-on-error`.
- [ ] **Step 2: Run them.** `python3 -I .github/ci/test_ci.py`. Expected: all fail.
- [ ] **Step 3: `setup`.** Installs clang, lld and just, with `wasm: true` also wabt (its `bin` in `PATH`), and the Rust of `rust-toolchain.toml` in one step before anything runs cargo in parallel. Takes the compiler pair from the artifact `compiler` and exports `BLOOD_COMPILER=$GITHUB_WORKSPACE/logs/blood-ci` and `BLOOD_STD_STORE=$GITHUB_WORKSPACE/logs/std-ci`.
- [ ] **Step 4: `compiler.sh`.** Fetches `blood-fork/`; if its commit is not on GitHub, the message is ``blood-fork is at <commit>, which is not on GitHub. Push it to blood-rustc first.`` and the exit is 1. Installs Blood with `blood-fork/tools/install/install.sh` in the version that `omc/bin/blood.sh` names, runs `just blood`, has the compiler print its version, and writes `compiler.tar.zst` with both, under another name first and then renamed. Only a finished file is cached, with the key `compiler-<commit>-<hash of compiler.sh>`. With a hit nothing is built.
- [ ] **Step 5: The workflow,** named `pull request`. Jobs: `list` (runs both test files, then `jobs.py`), `compiler`, `run` (the matrix, needs both, `name: ${{ matrix.job.name }}`, `timeout-minutes: 90`), `all green` (`if: always()`, needs all three, runs `all-green.py`). `concurrency` is by pull request, and ends an older run of a pull request only, never one of `main`. Values from the matrix reach the shell through `env:`, never by `${{ }}` inside of `run:`.
- [ ] **Step 6: Run the tests** and actionlint (the released binary, its checksum checked, into `.cache/`). Expected: `OK`, no finding.
- [ ] **Step 7: Commit** `ci: check, verify and every crate for each pull request`.

### Task 4: Green on GitHub

Done by the controller with fix agents, as it needs pushes.

- [ ] **Step 1:** push the branch, open a draft pull request, wait for the run.
- [ ] **Step 2:** for each red job find the cause from its log. A missing tool goes into `setup`. A test that depends on time or on the number of cores is mended in the test. A suite that is red on `main` for a reason of its own is reported to the owner, not hidden.
- [ ] **Step 3:** show on a throwaway branch, never merged, that a lost test and a crate that does not compile each turn `all green` red. Delete the branch.
- [ ] **Step 4:** write the times of a run into `docs/status.md`, and into `omc/AGENTS.md` that a pull request runs all of it.
- [ ] **Step 5:** merge when `all green` is green, then make `all green` the required check in the ruleset `main`.
