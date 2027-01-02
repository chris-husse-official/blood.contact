# `scraper`, as it is today

The crate [scraper](https://crates.io/crates/scraper) 0.29.0 with its default features, imported by its name in [`package.blood`](package.blood). 272 functions
are there and 399 are left out: `blood rust scraper` lists them, each with its reason.

[`ratchet.tests`](ratchet.tests) has each test and how far it comes. `just import scraper` runs them all and keeps it up to date.

- **Source:** https://github.com/rust-scraper/scraper, tag `v0.29.0`, `scraper/`. Each test has the name that `cargo test -- --list` gives it there.
- **Licence:** ISC, as the crate's own: [LICENSE](LICENSE). A translated test is a derived work.

`ego_tree`, `html5ever`, `markup5ever`, `selectors` and `tendril` are named beside it in `package.blood`: types of them stand in the functions of `scraper`.

## What is not translated

Nothing: all 32 tests are here.
