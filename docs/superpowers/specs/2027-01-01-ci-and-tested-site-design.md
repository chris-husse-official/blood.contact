# A pipeline for pull requests, and a website made of tested code: design

Status: approved by the owner · 2027-01-01

"Owner" marks what the owner has asked for or picked. The rest are this session's calls, open to correction.

## Intent

**Why:** nothing on GitHub tests this repository today. Gates run on one overloaded machine, no gate runs the suites of the crates, and the website shows
code that nobody has run: its import example does not even compile with the release that the page links.

Owner: "For each PR, we need to run check and verify", "each crate we imported to run on its own runner", and "we can NEVER put code on the website
verbatim. it must come from a code reference in an actively tested code portion".

## Goals

1. Every pull request runs `check`, `verify`, each imported crate in a job of its own, and each example in a job of its own. (Owner)
2. A crate's job starts on a clean machine: it downloads the crate, generates the wrapper and runs the Blood tests of its package. (Owner)
3. Nothing merges into `main` unless all of it is green.
4. All code on the website is a reference into `examples/<project>/`, a Blood project that is compiled and tested. (Owner)
5. The site's build fails if a reference breaks or what it points to has changed, until an LLM has looked at the new code and the text around it. (Owner)
6. The list of crates comes from the folders of the crates and has all of them. The feature map comes from `features.toml`. (Owner)
7. Code on the live site works with the release that the live site links. (Owner)

## Non-goals

- Runners for macOS, Windows or arm64. (Owner, earlier: no macOS, no Linux on arm for now)
- Building the release itself: that is `fork-release.yml` in `blood-rustc`.
- Measuring speed on GitHub's runners.
- Changing what the gates or the suites test.
- Finishing `import-crates`. It is on a local branch of another session. This work neither waits for it nor merges it, and is done without a tutorial on the site. Its example
  and tutorial are added as the first new project in `examples/` once a release can run them.

## Anti-goals

- A red job that is skipped, retried until green, or marked as allowed to fail.
- A list kept by hand of crates, examples, numbers or features.
- A way to put code on the page that goes around the references.
- An LLM in the pipeline that accepts changed code by itself. The pipeline only fails; whoever works on the pull request does the review.

## Constraints

- Free plan, public repository: about 20 jobs at once for the whole account, which the compiler fork shares, at most 256 jobs in one matrix, standard
  Linux runners with 4 cores and 16 GB. More jobs than that wait. These numbers are from third-party pages and have to be checked against GitHub's own.
- Pull requests from strangers run this code: read-only token, no secrets, `pull_request` and never `pull_request_target`. Actions are pinned to commits.
- `omc/AGENTS.md`: no test depends on the speed of the machine.
- The compiler is the commit of the submodule `blood-fork/`. A pull request whose commit is not on GitHub fails, and the message says so.
- The gates install nothing. What they need is installed by the workflow: clang, lld, node, wabt with `wasm2c`, just, and the Rust of `rust-toolchain.toml`.

## Approaches

**Where the crates run**

| | For | Against |
|---|---|---|
| **A job for each crate, on GitHub's runners (chosen)** | Shows which crate broke; clean machine; free | More than 20 wait in a queue |
| One job for all crates | Simple | Slow, and hides which one broke |
| The owner's machine as a runner | 16 cores | Already overloaded, and strangers' code would run on it |

**When the site updates.** Owner picked the first.

| | For | Against |
|---|---|---|
| **With each compiler release** | Examples, page and download always fit; examples can use new syntax at once | A typo waits for the next release |
| On every merge, examples tested with the release that is linked | Typos go live at once | New syntax cannot enter the examples before its release |

## Part 1: the pipeline

```
compiler ─┬─ check
          ├─ verify: kinds 0…7, and the rest in its own jobs
          ├─ crate: <each>
          ├─ example: <each>
          ├─ site
          └─ all green        the one required result
```

- **Runs on** pull requests to `main`, and on pushes to `main` so that `main` has a result of its own. A new push to a pull request ends its older run.
- **compiler** builds the fork's compiler and its std store once (`just blood`), and hands the pair to all other jobs as `BLOOD_COMPILER` and
  `BLOOD_STD_STORE`, which the gates already accept. It is cached by the commit of the submodule, so it is built only when that changes.
- **check** is `just check`, whole.
- **verify** is everything that `just verify` runs, in parts that run side by side. `omc/bin/verify` stays the one list of these parts: the workflow asks it for
  them, and a test fails if the parts together are not the whole. `kinds` is eight jobs, one for each shard.
- **crate** has a job for each name that `just ports` prints, and runs `just port <name>`. That builds the bridge, which downloads the crate, runs the tests on
  strict x64, the pending tests, the refused uses and the ratchet. At the moment these are 27 names: 16 folders at the root and 11 that are only in `e2e/`.
  `just ports` prints a 28th, `landing_page`, since the site's own bridge looks like a crate's. That bridge moves, so that the recipe is right.
  A job also fails if the run has changed a tracked file: `port ratchet` writes new tests into `ratchet.tests`, and on a runner nobody would see that they were not committed.
  Downloads of crates are not cached, as the owner wants each job to fetch them.
- **Crates imported by name:** when `import-crates` has been merged, each folder of `tests/imports/` is a job too, with `just import <name>`. There, `blood` itself
  downloads the crate and generates the wrapper, and nobody writes Rust. Crates with a bridge written by hand keep their jobs.
- **The lists are made in the run** from the folders, so a new crate or example has its job without a change of the workflow. An empty list is an error.
- **No job stops another.** Each failed job shows the command that repeats it on one's own machine.
- **all green** runs always, and fails if any job failed, was cancelled or was skipped. It is the only required check in the ruleset of `main`, so new jobs never need a change
  there. **This also ends direct pushes to `main`.**
- **Tests that fail on 4 cores** are mended one by one, in the test. If a test turns out to need more than such a runner has, the owner is asked.

## Part 2: the website from tested code

### Examples

- `examples/<project>/` is a normal Blood project: `package.blood`, sources, tests, and a `README.md` of a line or two. Each tutorial is one. (Owner)
- Each has a job that builds it, runs its tests and runs its program, as its reader would.
- **Code that must be refused** is in the example too, in the form that `e2e/refused-*` has. The compiler's message on the page is what the compiler printed.
- **What programs print** on the page comes from running them. This holds also for panels one can click: each state they can show is a case in the example's tests.
  The `regex` panel really runs the crate in the browser and stays as it is.
- **Commands** on the page (install, `rustup`, `blood new`, `blood run`) are code as well: they come from a script of the example which the example's job runs in a clean home directory.
  The install command is run when a release is linked, as it downloads that release. The Windows one is run on a Windows runner then.

### References

- A section in a source file begins with a comment `site: <name>` and ends with `site: end`. The markers are not shown. Sections do not overlap.
- The site names it as `examples/<project>/<file>#<name>`. The build reads the section, colours it and puts it in place. Panels that animate code address parts of the section by markers too, not by text of their own.
- **The build refuses code in the site's own sources.** Everything that is shown as code goes through one function that takes a reference, and a check looks for any other way
  into the code style. The short type names of "types cross" become references to `rust/` or an example as well.

### The lock file

`landing_page/references.lock` has for each reference: where it is used, the code of the section and the text that stands with it as they were accepted, and one sentence on why they fit.

- The build fails if a reference leads nowhere, if the code or the text is another one than in the file, or if the file has an entry that nothing uses.
- The message shows the old and the new code, the old and the new text, and what to do. Both old ones are in the file and not looked for in git: the jobs have no history, and a squashed branch loses its commits.
- `just site-review` lists what is open. `just site-accept <reference> "<why it still fits>"` writes the entry. It takes one reference at a time; there is no "accept all". `just site-drop <reference>` takes out an entry that nothing uses.
- `omc/AGENTS.md` gets the rule: read the new code and the text around it, correct the text if it no longer fits, and only then accept. The pull request shows the entry, so a person can see what was decided.

### What is generated

| On the page | From |
|---|---|
| List of crates and their number | the `Cargo.toml` and `port.toml` of each suite, later `package.blood` in `tests/imports/`. Every crate that a suite names as a direct dependency from crates.io, each once, without a choice by hand. The page calls them the crates that our suites use, and the number (34 today) changes with that |
| Tests that pass, of how many | the ratchets and mappings that `docs/coverage.md` is made from |
| Feature map and its numbers | `features.toml` |
| Speed | a data file with the date and the commit. The recipes behind the four tabs write it: `bench`, `demo-server`, and those for texts and lists. They only print today. Measured anew once, when the machine is quiet. Measured on the owner's machine, as shared runners are too uneven. The name of the machine is not in it |
| Version, toolchain, download address | the file that names the linked release, and `rust-toolchain.toml` |

The same commit always gives the same bytes. The pipeline builds the site twice and compares. Generated files are not committed. The browser tests take their expected numbers from the same sources.

### How the site goes live

1. Pull requests build the site with the compiler of the pull request and run its browser tests. Nothing is published.
2. A release of the fork is made from the commit that `blood-fork/` has on `main`.
3. A pull request here changes one file, `landing_page/release.toml`: the tag. That file is the only thing that publishes the site.
4. For that pull request the pipeline also installs the finished download by the page's own command, and with it, not with a compiler built from source, tests every example and builds the site. It fails if the release was not made from the commit of `blood-fork/`.
5. Merging it publishes the site that was tested.

No job needs a secret for this, and a person decides when a release goes live. Between two releases the live site does not change.

### Order

1. Link the install commands and archives of the live site to `v0.0.28-rust.1`. Today they say `latest`, so a new release would change what an old page installs. Also take the import example and the tutorial off the live site: that code does not run with the release it links. They come back with the release that has `import-crates`. The hero, the demo and the other panels stay.
2. Part 1, by itself and useful by itself.
3. `examples/`, references, lock file and generated parts. Every piece of code on the site is moved or removed.
   Before this merges, publishing is switched off and `pages.yml` is deleted: it builds from an old commit, which has no `examples/`. The live site then stays as it is until step 4.
4. Publishing by release is written anew, in place of the old `pages.yml`. The first one needs a new release of the fork.

**Work outside this repository's files,** part of the plan and done by the session that builds it:

- In the fork: merge `release/rust-1`, where the release workflow is, into `spike-rust-view`. The two have gone apart, and another session works on that branch, so it is done in agreement with it.
- Move `blood-fork/` to the result and push the tag of the next release. A release takes about 20 minutes on GitHub. It is made once, for step 4, and the owner is told before.
- In the settings: "all green" as the required check of `main`, as soon as part 1 has been green once.

## Done when

1. A pull request shows a job for each crate and example, and cannot be merged while one is red.
2. A new folder of a crate or an example gets its job with no other change.
3. Shown on trial branches: a broken crate, a lost test, a renamed section, a changed section and a code text typed into the site each fail, with a message that says what to do.
4. No code, number or list on the site is typed by hand, and the site of a commit is the same each time.
5. The live site has been published by a change of `release.toml`, with examples that ran on that download.

## Left to the builder

The names of jobs and files; how artifacts are handed on; how `verify` lists its parts; which language the tools are in; how code is coloured and how animated panels find their parts;
how many examples there are and which panel belongs to which; whether `demo/` moves into `examples/`.
