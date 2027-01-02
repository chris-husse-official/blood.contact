# The website

The page about this product, and the feature map (`feature-map.html`). Written in Blood with blood-web; one panel runs
the Rust crate `regex` in the browser.

- `./build.sh` builds it into `dist/`, which is not committed. It uses the compiler of `blood-fork/` that the gates use, or
  the one in `BLOOD_COMPILER` and `BLOOD_STD_STORE`.
- GitHub builds the site with the release named in `release.toml` and the driver that fits it, which is in `.github/workflows/pages.yml`, and
  publishes it, only when somebody starts that workflow: publishing is switched off until it is done by release. The
  install commands on the page name that release too. They come from `examples/start/`, with its tag for `$RELEASE`.
- `./test.sh` tests `dist/` in Firefox, served under `/blood.contact/` as on GitHub. It needs Node 22 and a Firefox with
  WebGL2; `FIREFOX_GL` names another one than the one in `PATH`. Without a graphics card Mesa's software renderer draws it, which
  headless Firefox finds only through an X display: on GitHub the test starts an Xvfb, elsewhere `DISPLAY` has to name one. It fails
  without WebGL2, and if not all of its parts have run and passed. No check has a limit of time: what never comes is waited for
  until you stop it, and the last line `wait` of a part says what it is.
- `just site` builds the site twice, once here and once in a copy that shares no cache with it, fails if the two differ, and runs
  `test.sh`. Each pull request runs it as the job `site`, which keeps `dist/` for 7 days as the artifact `site` of the run.
- `SITE_URL=https://example.org ./build.sh` builds it for another address. The links between the pages are relative; the
  address is only in the canonical links, the sitemap and the 404 page.

The borrowing and serde panels, the list of types and the install commands show code by reference. `app/code.blood` has the functions for it, which take the name of a
section in a tested file, as `examples/borrowing/src/main.blood#call`. The build cuts the sections out (`tools/site_data.py`)
and stops if one is not there, or if a use and its section do not name the same parts. `tools/sections.py` says how a section and its parts are marked. `just check` runs the tests of
these tools, `tools/test_*.py`.

Somebody has to have read each piece of code with the text beside it. In the page's source that text stands between `// beside: <reference>`
and `// beside: end`. A new sentence about the code goes inside: nobody is asked to read what stands outside. `references.lock` keeps the code
and the text that were accepted, and why they fit. It needs no commit for that, so a branch can be squashed. When either changes, the build
stops and shows what has changed until it is accepted again: `just site-review` shows what is open, `just site-accept` accepts one,
`just site-drop` takes out an entry that nothing uses.

Code that comes onto the page another way stops the build too, also in the CSS and in the files of `public/` and `fonts/`, which are copied as
they are. What may is in `ALLOWED` and `COPIED` in `tools/lock.py`, with the reason.

`tools/facts.py` counts on each build what the page says in numbers: the crates are those that our suites name in their `Cargo.toml`, the tests
of the crates are the sums of `docs/coverage.md`, and the feature map is `features.toml`. The build stops when one of them cannot be read.
The speeds are measured and not counted: `speed.toml` has them with their date and commit, and `tools/speed.py` calculates shares, headlines and sentences.
`just site-speed` measures them anew, on a machine that does nothing else. `test.sh` takes what it expects from `target/facts.json`, which the same build writes.

To switch it on: in the repository's Settings, Pages, set the source to "GitHub Actions". A private repository needs a
paid plan for that, and the website is public either way.

## Not ours

- The design and much of the code come from blood-lang.org, MIT: `LICENSE-blood-lang`. `blood-web/` has its own licence.
- The fonts are under the OFL, its texts beside them in `fonts/`.
- The Rust logo (`tools/rust-logo.svg`) is CC BY 4.0, from rust-lang/rust-artwork. The page draws it changed and says so.
