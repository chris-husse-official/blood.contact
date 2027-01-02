# `jiff`, as it is today

The crate [jiff](https://crates.io/crates/jiff) 1.2.0 with its default features, imported by its name in [`package.blood`](package.blood) alone. 1204 functions
are there and 506 are left out: `blood rust jiff` lists them, each with its reason.

[`ratchet.tests`](ratchet.tests) has each test and how far it comes. `just import jiff` runs them all and keeps it up to date.

- **Source:** https://github.com/BurntSushi/jiff, tag `1.2.0`, `crates/jiff/`. Each test has the name that `cargo test -- --list` gives it there.
- **Licence:** the Unlicense or MIT, as the crate's own: [COPYING](COPYING). A translated test is a derived work.

## What is not translated

Of 2078 tests, 232 call something that the crate keeps to itself, and 109 are about Rust only: the size of a type, a macro, a lifetime, `Send`, another crate such as
`serde_yaml`, or an example that must not compile or does not run.

| File | Calls something private | For example | About Rust only |
|---|---|---|---|
| `CHANGELOG.md` |  |  | 7 |
| `COMPARE.md` |  |  | 16 |
| `src/civil/date.rs` | 4 | `Date::from_unix_epoch_day` | 2 |
| `src/civil/datetime.rs` |  |  | 2 |
| `src/civil/time.rs` | 8 | `Time::from_nanosecond` | 2 |
| `src/error/mod.rs` | 1 | `Error::context` | 2 |
| `src/fmt/buffer.rs` | 14 | `fmt::buffer::BorrowedBuffer` |  |
| `src/fmt/friendly/mod.rs` |  |  | 5 |
| `src/fmt/friendly/printer.rs` |  |  | 1 |
| `src/fmt/mod.rs` |  |  | 1 |
| `src/fmt/offset.rs` | 20 | `fmt::offset::Parser` |  |
| `src/fmt/rfc2822.rs` |  |  | 1 |
| `src/fmt/rfc9557.rs` | 15 | `fmt::rfc9557::Parser` |  |
| `src/fmt/serde.rs` |  |  | 41 |
| `src/fmt/strtime/parse.rs` | 13 | `BrokenDownTime::parse_mono` |  |
| `src/fmt/temporal/mod.rs` |  |  | 3 |
| `src/fmt/temporal/parser.rs` | 38 | `fmt::temporal::parser::DateTimeParser::parse_date_spec` |  |
| `src/fmt/temporal/printer.rs` | 14 | `fmt::temporal::printer::DateTimePrinter::print_date` |  |
| `src/lib.rs` |  |  | 2 |
| `src/signed_duration.rs` | 5 | `SignedDuration::as_hours_with_remainder` | 4 |
| `src/span.rs` | 6 | `Span::to_invariant_duration` | 3 |
| `src/timestamp.rs` |  |  | 2 |
| `src/tz/concatenated.rs` | 4 | `tz::concatenated::ConcatenatedTzif` |  |
| `src/tz/db/concatenated/mod.rs` | 1 | `tz::db::concatenated::Database` |  |
| `src/tz/db/mod.rs` |  |  | 4 |
| `src/tz/db/zoneinfo/mod.rs` | 3 | `tz::db::zoneinfo::inner::walk` |  |
| `src/tz/mod.rs` |  |  | 4 |
| `src/tz/offset.rs` | 1 | `Offset::constant_seconds` |  |
| `src/tz/posix.rs` | 1 | `tz::posix::TimeZoneFormatter` |  |
| `src/tz/system/mod.rs` | 4 | the module `tz::system` |  |
| `src/tz/timezone.rs` | 4 | `TimeZone::next_transition` | 2 |
| `src/tz/tzif.rs` | 4 | `jiff_core::tz::tzif::TimeZone` |  |
| `src/tz/zic.rs` | 52 | the module `tz::zic` |  |
| `src/util/b.rs` | 2 | `util::b::Year::check` |  |
| `src/util/round.rs` | 16 | `util::round::Increment` |  |
| `src/zoned.rs` |  |  | 2 |
| `tests/` | 2 | `crate::util::b` | 3 |
