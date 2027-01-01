# Website from tested code: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** All code, messages, lists and numbers on the website come from files that the pipeline tests, and the build fails until someone has looked at a change.

**Architecture:** One generator in Python, `landing_page/tools/site_data.py`, runs at the start of `build.sh`. It reads the references in the site's Blood sources, cuts the
sections out of `examples/`, checks them against `landing_page/references.lock`, and writes `app/*_data.blood`, which git ignores. Each example is a job of the pipeline, and so is the site.

**Tech Stack:** Python 3.12 (standard library), Blood with blood-web, bash, just, GitHub Actions, Node and Firefox for the page tests.

**Spec:** `docs/superpowers/specs/2027-01-01-ci-and-tested-site-design.md`. This is step 3 of its Order. Step 4, publishing by release, has a plan of its own afterwards, as it needs work in the fork.

## Global Constraints

- "we can NEVER put code on the website verbatim. it must come from a code reference in an actively tested code portion." (Owner)
- A section begins with a comment `site: <name>` and ends with `site: end`. Sections do not overlap. The markers are not shown.
- A reference is written `examples/<project>/<file>#<name>`. Files of `rust/` are allowed too.
- There is no "accept all": `just site-accept` takes one reference and one sentence.
- The same commit gives the same bytes. Generated files are not committed.
- The name of the machine that measured is nowhere in the repository.
- The look of the page does not change, except where a text was wrong.
- No job has a secret or a token that can write. Actions are pinned to commits. No test depends on the speed of the machine.
- Agents do not run `just check`, `just verify` or the suites of crates on this machine. The pipeline runs them.
- Publishing is off from Task 1 until the plan for step 4.

## Review Focus

1. A section is renamed or its `site: end` is lost: the build names the file, the line and the use. (Task 2)
2. Only the text beside the code changes: the lock is open again, as for changed code. (Task 3)
3. Code that has `"`, `\`, `<`, `&` or `${` in it: the page shows exactly the bytes of the source. (Task 2)
4. Someone puts code into the page with `raw_html`, or with a class `tk-`, `source-text`, or in a `pre`: the build refuses it. (Task 3)
5. A new folder in `examples/` without a test: its job fails, and does not pass with nothing tested. (Task 1)

## Files

| File | What it is for |
|---|---|
| `examples/<project>/` | `package.blood`, `README.md`, `bridge/` if it needs Rust, `src/`, `expected/`, `refused/`, `commands.sh` |
| `landing_page/tools/sections.py` | finds sections and parts in a file |
| `landing_page/tools/colour.py` | colours Blood, Rust and shell with the classes that the page has: `tk-k`, `tk-t`, `tk-f`, `tk-s`, `tk-n`, `tk-a`, `tk-p` |
| `landing_page/tools/lock.py` | `references.lock`: check, review, accept |
| `landing_page/tools/facts.py` | crates, counts of tests, feature map, speed, release |
| `landing_page/tools/site_data.py` | calls these, and writes `app/{code,facts,map}_data.blood` |
| `landing_page/tools/test_*.py` | their tests, run by `just check` |
| `landing_page/{references.lock,speed.toml,release.toml}` | what was accepted; what was measured; which release is linked |

---

### Task 1: Examples have jobs, and publishing is off

**Files:** Create `examples/{borrowing,serde}/`. Modify `justfile`, `.github/ci/{jobs.py,test_lists.py,test_ci.py}`, `.github/workflows/pages.yml`, `.gitignore`, `docs/status.md`.

**Interfaces, produces:** `just examples` prints the names of the folders. `just example <name>` builds, tests and runs one. Jobs are named `example: <name>`.
In an example: `expected/<state>.txt` is what a test or a program printed; `refused/` is a package that must be refused, in the form of `e2e/refused-*`; `commands.sh` is run as a whole.

- [ ] In `pages.yml` remove the `push` trigger and keep `workflow_dispatch`. Its first comment says: switched off until the site is published by release.
- [ ] Write the failing tests in `test_lists.py`: each folder of `examples/` is in `just examples` and has one job; a name that is not `[A-Za-z0-9_-]+` is an error. An example without a `test "` in `src/` is an error.
- [ ] Add the recipes and the jobs. `just example` does this in order: bridge with `cargo blood`, `blood check`, `blood test --dev` on strict x64, `blood build` and run of `main`, the refused uses with `_refused`, `commands.sh` in an empty `HOME`. It fails if no test ran or if a tracked file changed. `BLOOD_DEV_STRICT=1` as elsewhere.
- [ ] `examples/borrowing`: the function `longer` in `bridge/src/lib.rs`, a use of it with the arguments in both orders, a test for each, and `refused/` with the move of `name` while `best` is alive. The program writes what the panel shows.
- [ ] `expected/move-too-soon.txt` is the compiler's own message. A test compares it with what the compiler prints now; `just example borrowing accept` writes it anew.
- [ ] `examples/serde`: the struct `Observation` of today's panel, written by `serde_json`. One test for each state that the panel can show (three craters, each present or not), against `expected/`.
- [ ] Break each of the two once (a wrong expected file, a use that is no longer refused) and see it fail. Put the output into the report.
- [ ] Commit.

### Task 2: References become code on the page

**Files:** Create `tools/{sections,colour,site_data}.py`, `tools/test_sections.py`, `tools/test_colour.py`. Modify `build.sh`, `app/ex_borrowing.blood`, `app/ex_derives.blood`, `.gitignore`, `justfile`.

**Interfaces, produces:**

```python
# sections.py
@dataclass(frozen=True)
class Section: file: str; name: str; first: int; lines: tuple[str, ...]; parts: dict[str, tuple[int, int, int]]   # line, from, to
def sections(path: Path) -> dict[str, Section]      # raises SiteError with file:line
# colour.py
def rows(lines: Sequence[str], language: str) -> list[str]   # HTML of each line, escaped. language: blood | rust | sh | text
```

```
// in the site's Blood sources, the only way to code
code_rows("examples/borrowing/src/main.blood#call", mut v)
code_part("examples/borrowing/src/main.blood#call", "arguments", mut v)
code_text("examples/serde/expected/herschel.txt", mut v)      // a whole file, for what was printed
```

- A part is a comment at the end of a line in a section: `// site-part: <name> "<text>"`. The text has to be on that line exactly once. The comment is not shown.
- Common indentation of a section is taken off. In shell files the comment sign is `#`.
- The argument has to be a literal. Anything else is an error, as the generator could not see it.

- [ ] Tests first: a section, two sections, one in another (error), no end (error with file and line), the same name twice (error), a part that is there twice (error), indentation, and `"`, `\`, `<`, `&`, `${` come back unchanged when the HTML is stripped again.
- [ ] Tests for colours: today's eight pieces of code give the same classes as the HTML that is typed into the panels now.
- [ ] Write the generator, `app/code_data.blood` and the three functions. `build.sh` calls it first and stops if it fails.
- [ ] Move the borrowing panel over. Swapping shows the other section, not a text of its own. The error line is `expected/move-too-soon.txt`.
- [ ] Move the serde panel over. What it shows for a crater is the file in `expected/`.
- [ ] Take out the parts of `ex_derives.blood` that no one can reach (CLI, SoA, HTTP: code, state and drawing). Look first at what the page really draws.
- [ ] Build the site, run `test.sh`, and compare photos of both panels before and after. Commit.

### Task 3: The lock file, and no way around it

**Files:** Create `tools/lock.py`, `tools/test_lock.py`, `references.lock`. Modify `site_data.py`, `justfile`, `omc/AGENTS.md`, `omc/bin/check`.

**Interfaces:** consumes `sections()`. Produces `just site-review`, `just site-accept <reference> "<why it fits>"`.

- The text that stands with a reference is what is between the comments `// beside: <reference>` and `// beside: end` in the site's source. Each use needs one, in the same file.
- An entry of `references.lock` (TOML, sorted by reference): `reference`, `used_in`, `code` and `text` (sha256), `commit` (where the accepted code can be read), `why`.

- [ ] Tests first, each with the message that a person sees: changed code, changed text, reference to nothing, entry without a use, use without an entry, use without `beside`, `site-accept` with an empty reason or two references.
- [ ] Tests for the way around: `raw_html` with anything that is not one of the named constants for pictures, a class `tk-`, `source-text` or `source-row`, `v.pre` and `v.code` outside the code functions. The list of what is allowed is in `lock.py`, each with a reason.
- [ ] Write it. For changed code the message shows a diff with the accepted version, which `git show <commit>:<file>` gives. In a shallow clone without that commit it says so and shows the new code.
- [ ] `just site-review` lists all that is open, with code, text and the command to accept. `just check` runs the tests of the tools and the check of the lock.
- [ ] Read each section with its text, correct the text where it does not fit, and accept them one by one.
- [ ] Add the rule to `omc/AGENTS.md`: read the new code and the text beside it, correct the text if it no longer fits, and only then accept. Commit.

### Task 4: Crates, numbers, features and types

**Files:** Create `tools/facts.py`, `tools/test_facts.py`. Modify `tools/map_data.py`, `builder/main.blood`, `app/ex_map.blood`, `test/page.mjs`, `.gitignore`. Delete `app/map_data.blood` from git.

**Interfaces, produces:** `facts_data.blood` with `CRATES`, `CRATE_COUNT`, `TESTS_PASS`, `TESTS_ALL`, `PORTED`; `target/facts.json` with the same and the map's numbers, for the page tests.

- Crates are the direct dependencies from crates.io in `<crate>/bridge/Cargo.toml`, in `conformance/<suite>/Cargo.toml` of the suites in `others` and `kept`, and in `tests/imports/*/package.blood`. Each once, under its real name (`package =`), sorted. None is left out by hand.
- The page says: "the crates that our suites use". It shows all of them, not 25.
- `TESTS_PASS` of `TESTS_ALL` comes from the same function that writes `docs/coverage.md`, or from that file if a test shows that it is up to date.

- [ ] Tests first: a renamed dependency, a dependency by path, the same crate in two suites, a suite without one, an empty list (error), and the real repository with at least the crates that the page names today.
- [ ] Write it, and use it in the page. Headline and sentence are made from the numbers.
- [ ] "types cross": each row is a reference to a test in `rust/` or to an example, with the Rust side and the Blood side. A row without such a test gets one or goes.
- [ ] `page.mjs` takes each number it expects from `target/facts.json`, and has none of its own.
- [ ] Build twice in two directories and compare with `diff -r`. Commit.

### Task 5: Speed, commands and the linked release

**Files:** Create `speed.toml`, `release.toml`, `examples/start/`. Modify `justfile`, `app/ex_bench_gpu.blood`, `app/ex_hero.blood`, `facts.py`, `.github/workflows/pages.yml`.

- `release.toml` has one key, `tag = "v0.0.28-rust.1"`. `HERO_RELEASE` and the version on the page come from it.
- `speed.toml`: `date`, `commit`, and rows with `tab`, `name`, `blood`, `rust`, `unit`, `better = "less" | "more"`. Shares, headlines and sentences are calculated.
- `examples/start/commands.sh` has what the page tells a person to type, with `$RELEASE` in the address of the download. The page puts the tag in. The section `install` runs only when `RELEASE_TEST=1`, which step 4 sets.

- [ ] Tests first: shares for both directions, rounding as on the page today, a row with 0 (error), a tab without rows (error).
- [ ] `just site-speed` runs `bench`, `demo-server`, and the recipes for texts and lists, reads their output and writes `speed.toml`. It refuses to measure if the load is above 2, and says so.
- [ ] Put the numbers of today's page into `speed.toml` with their real date and commit. They are measured anew when the machine is quiet: tell the controller, do not wait for it.
- [ ] Move the hero's commands over. Accept the new references. Commit.

### Task 6: The site is a job

**Files:** Modify `.github/ci/{jobs.py,test_lists.py}`, `.github/actions/setup/action.yml`, `landing_page/{build,test}.sh`, `justfile`, `docs/status.md`, `landing_page/README.md`.

**Interfaces, produces:** `just site` builds twice, compares, and tests in Firefox. The job is named `site`.

- [ ] First find out whether Firefox draws WebGL2 on GitHub's runner without a graphics card. If not, `test.sh` gets what it needs there (Mesa's software renderer, a virtual screen of its own). The part `nogl` stays a case of its own and is never what all others fall back to.
- [ ] The job fails if a part of `test.sh` was left out. It keeps the built site as an artifact for 7 days, so that one can look at it.
- [ ] Trial branches, never merged: a renamed section, a changed section, a changed text, a piece of code typed into the page. Each turns `all green` red with the message of Task 2 or 3. Close and delete them.
- [ ] Update the docs. Commit.
