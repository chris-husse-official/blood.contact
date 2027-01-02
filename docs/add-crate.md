# Adding a crate

**A new crate is added with `/import-crate <name>`** ([the skill](../.claude/skills/import-crate/SKILL.md)). It imports the crate as it is, into `tests/imports/<name>/`, translates its public-facing tests, and writes the stage of each
into `ratchet.tests`. It adds no support and writes no Rust. `just import <name>` runs them again: no gate does, and a stage that falls or a test that is gone is an error.

The rest of this page is about the bridge itself, and about the crates that have a **bridge written by hand**. [The list of features](#the-list-of-features) and [the crate `rust`](#the-crate-rust) count for both ways.

Three rules come before everything else:

1. **Here, a crate's tests run only when somebody works on that crate:** `just port <crate>`. Neither `just check` nor `just verify` runs them. On GitHub each pull request runs those of every crate, each in a job of its own.
2. **A crate never loses a test.** `<crate>/ratchet.tests` has the name of every test that has passed. `just port <crate>` fails if one of them is gone, and adds the new ones. Commit it with the work.
3. **What a crate teaches the bridge gets a test of its own in `rust/`,** the crate that the gates run. Every feature that was built for a crate, and every bug that one has shown, is there
   as the smallest case that needs it. Without that case the work on the crate isn't done, as no local gate would notice that it broke. See [The crate `rust`](#the-crate-rust).

## The list of features

`features.toml` has every feature of Rust, named after the Rust Reference, and whether Blood can use it. It is the first ratchet: `just check` fails if a feature falls or disappears.
`just features status=no crate=tantivy` shows what tantivy is missing, `just features type.slice` all about slices, and the id of one feature everything about that one.

| Status | Meaning | What proves it |
|---|---|---|
| `yes` | It works | `test`: a test that a gate runs. Without one it is `unknown` |
| `no` | We could support it, and don't | `test = "rust/missing/<id>.rs"`: the smallest Rust that shows it. It has to be refused, for the reason in its first line |
| `never` | Blood itself has to change first | the same, or where Blood refuses the use and not the driver: `test = "rust/refused/src/<file>.blood: <the line>"` |
| `unknown` | Nobody has tried | |

A feature that works in part is split by `part_of`. Each part has one of these, never parts of its own, and the whole is shown as `mark`. Nobody writes `mark`. What nobody wants has `out` with the reason instead of a status.

**When you work on a feature:**

1. Look it up. If it is not there, add it, with its example in `rust/missing/`.
2. Build it. As soon as it is accepted, `just check` is red: move the example to `rust/bridge/src/`, write its test in `rust/src/`, and set `yes`.
3. **If you have tried and it does not work, you create the issue,** and put its address into `issue`: what you tried, where it stopped, and the smallest example. For `no` it goes to this repository. If Blood itself has to change, search
   Blood's tracker first, and set `never`: the ratchet takes that step down only with an `issue`. Nobody creates an issue for what has not been tried.
4. Give it a module of its own, in the driver and in Blood, where that is possible, and name both in `driver` and `blood`. [bridge.md](bridge.md#7-changing-the-bridge) says what goes where. A kind of value is never
   written into the files that only ask the kinds.

## The crate `rust`

`just check` and `just verify` test the bridge with Rust that we have written for it, not with crates of others. It grows with every crate that is added.

```
rust/
  bridge/src/<module>     the Rust side: for everything that the bridge can do, the smallest item that needs it
  src/<module>/           its tests, `<topic>_tests.blood`
  refused/src/<module>.blood   what has to be refused, each line with `// refused: <code>` at its end
```

| Module | What it covers |
|---|---|
| `geom` | the first things: structs by value, objects, errors, closures that are lent, when something is dropped, a panic |
| `shapes` | every kind of parameter and result, objects that borrow, enums of objects |
| `lend` | what is lent and for how long: views, places, `&mut`, small and wide values, that borrowing allocates nothing |
| `inside` | what crosses alone in another way, or is no key in Blood, as a part of data |
| `nested` | data in data, at the sizes where the encoding changes |
| `values` | values of `std` that have a form of their own in Blood: `NonZero`, raw pointers, `Range`, 128 bits, times, addresses, in every position |
| `calls` | type parameters, values of Blood in Rust's containers, closures that get and give them, values that end in Rust |
| `forms` | `expose` with `traits`, `with`, `as`; lists of objects, slices, ranges, arrays of any length, picked types, `impl Trait`, errors |
| `trusted` | `unsafe` functions, a `static mut`, `methods = [.., a]`, and features of the processor |
| `for_std` | traits that types of std have with one of the crate, and that two types of one struct have with each other |
| `letters` | names with letters that are not ASCII |
| `fixed` | constants and statics, of a module, a type and a trait |
| `traits` | what a type has from its traits without being asked: the text of `{:?}`, `clone_from` |
| `items` | one item for each form that an item or a trait can have, each with a test of its own |
| `marks` | what is left of the marks: `visible(data)`, `expose(data)`, `exact`, `enter` |
| `loose` | serde, and a view that is less strict |
| `threads` | `Send` and `Sync`, closures that Rust keeps and calls on another thread |
| `waits` | `async`: calls that wait, operations, `wait_any`, cancelling, a panic while waiting |

Beside it, `conformance/kinds` is made by a program (every kind of value in every other one), and `conformance/kept` has the mark `keeps_any`, `conformance/told` the mark `tells_types`: they hold for a whole crate and would make `rust` less strict. `conformance/unnamed` has no `pub type` for a collection of values: with one, as in `rust`, such a collection is an object.

**To add a case:**

1. Write the smallest Rust that shows it, in the module where it belongs: a function of a few lines, with no crate behind it. std is enough nearly always. For something that only happens with types of another crate there is
   `conformance/plainlib`, a crate without any marks. A dependency from crates.io is added only if the bridge treats that crate in a special way, as it does serde.
2. Write the test, see it fail without the change, then make the change in the driver or the compiler. If something has to be refused, the line goes into `rust/refused/`.
3. All items of a bridge crate share **one namespace in Blood**, whatever module they are in. So a name says what it belongs to (`LendToken`, `call_words`), and a type of std can be exposed once.
   What the bridge adds is inside of a type or of `Rust` (`X.Ref`, `Rust.Place`), so only the name `Rust` is taken.
4. A test that needs more than one thread has `// needs threads` as the first line of its body, as wasm32 leaves it out. `// needs unix` is the same for what wasm32 has no form of: a name of a file that is no text, or a time before 1970.
5. `just check`. It adds the names of new tests to `rust/ratchet.tests`, and fails if one is gone: commit that file too.

A new combination of kinds that are both there belongs into the generator of `kinds`, not here.

## The crate's own tests are the measure

A crate with a bridge counts as supported when the tests of its public API pass from Blood. For every crate there is a directory at the root of this
repository, and in it a translation of every one of those tests. A tool checks the mapping, so the claim doesn't rest on anybody's word.

## Layout

```
<crate>/
  port.toml        upstream repository, version, commit, licence, and the arguments of `cargo test`
  LICENSE*         that of the crate: a translated test is a derived work
  bridge/          the Rust side, a workspace of its own: `#[blood::expose]` lines, and as few functions written by hand as possible
  upstream.tests   every test of the crate: assertions, whether it panics, place, what it calls of the crate, id. Made by `just port-list`
  exclusions.toml  the tests that don't pass, by kind, each with its reason
  ratchet.tests    the names of all tests that have passed. `just port` adds to it, and fails if one is gone
  package.blood    the package `<crate>_port`
  src/             the translated tests that pass, in files named like the Rust files they come from
  pending/         the translated tests that a gap stops
gaps.toml          what the bridge can't do yet: each gap once, whatever number of crates it blocks
port/              the tool behind the recipes below
```

| Command | What it does |
|---|---|
| `just port-list <crate>` | Fetches the source, runs its tests, writes `upstream.tests`. The only one that needs the network |
| `just port-check <crate>` | Compares the tests with it. Runs nothing, takes no time: use it after every file |
| `just port <crate>` | Builds the bridge, runs `src/` on strict x64, checks, runs `pending/`, compares with `ratchet.tests`. With `full` also debug and release |
| `just port-wasm <crate>` | The same tests on wasm32 |
| `just ports` | The names that `just port` takes |
| `just coverage` | Writes `docs/coverage.md`; fails if fewer tests of a crate pass than it says |

A directory with a `bridge/` is found by itself. A crate that is only tried out has its bridge in `conformance/`, its package in `e2e/`, and a line in the list `others` of the justfile; `just port` and the ratchet are the same for it.

**While you work on a crate:** `just port-check <crate>` after every file, `just port <crate>` after every step, `just check` after every change of the driver or the compiler. That is enough to merge into the local `main`; `just verify` runs once before `main` is pushed.
After a change of the driver or the compiler also run `just port` for the crates that use what was changed: the local gates don't, and a pull request says it only later. The reasons in `gaps.toml` and a search for the mark say which.

## Rules

1. **Every test.** Unit tests, integration tests and doc tests, as `cargo test -- --list` gives them, for the pinned version, with the features in `port.toml`.
   The crate's own suite has to pass in Rust first.
2. **The name is the mapping.** A Blood test has the id of its Rust test as its name:

   | Rust | Id | File |
   |---|---|---|
   | unit test in `src/map/tests.rs` | `map::tests::insert` | `src/map/tests.blood` |
   | unit test or doc test in `src/map.rs` | as cargo lists it | `src/map_tests.blood` |
   | integration test in `tests/quick.rs` | `tests/quick.rs - contains` | `src/tests/quick_tests.blood` |
   | doc test | `src/map.rs - map::IndexMap<K,V,S>::shift_insert (line 696)` | with its file |

   Each id is there exactly once: as a passing test, or in `exclusions.toml`. No Blood test has an id that Rust doesn't have.
3. **Faithful.** The same inputs, the same calls of the crate's API, the same assertions. The tool compares the number of assertions, whether the test panics, and
   the names of the crate's functions that it calls. A difference needs a note directly above the test, `// Differs: <reason>`, which names each function that is not called.
   A test is never made easier to make it pass: it goes to `pending/` with the gap that stops it. Property tests stay property tests.
   **No result may depend on how fast the machine is**, also where the Rust test's does. "At least so long" is fine. "At most so long", "not yet" after a
   pause, and "the shorter timer wins" are not: let a thread wait for the other one (`std.sync.Latch`), put the timer that must not fire an hour away, and give
   what has to happen an hour. Say so in the `Differs` note. Fewer rounds are no answer to a slow machine.
4. **Exclusions have one of these kinds:**
   - `gap`: names an entry of `gaps.toml`, the tests, and in `stops` what Blood says about them. A test in `pending/` that passes is an error, one that is stopped by
     something else is an error, and so is a line in `stops` that stops nothing any more. So progress is always taken in, and a typo doesn't hide behind a gap.
     Only where no translation can be written, `untranslated` says why instead of `stops`.
   - `internal`: calls something that isn't public. `why` names the private item.
   - `rust-only`: checks something that has no meaning in Blood (macro syntax, `Send`, a trait's object safety). `why` says what.
   - `target`: not on this target, by the crate's own documentation (tokio's features on wasm).
5. **Ratchet.** No test that has passed is lost: `ratchet.tests` has their names. A line is only taken out by hand, when the test itself was wrong or upstream has renamed it, and the commit says why.
6. **Licence.** Each directory keeps the crate's licence and names the source.

A gap in `gaps.toml` has `what` is missing, `needs` (what a solution has to bring, and why it isn't there), and `case`, the smallest lines of Rust and Blood that show it.
A builder starts from these: with the pending tests as the test, and `just port <crate>` as the proof. Look for the gap there before writing a new one.

## The bridge

- **One bridge for each crate.** Expose types with all their methods (`methods` left out), one family of aliases for each generic type.
- **All aliases of a family have the bounds of the main type**, also where Rust asks for less. A value of Blood that is put into a map through an `Entry<K, V>`
  without `V: PartialEq` has no `eq` later, and the map's own `==` traps on it. Nothing says so when the bridge is built.
- **A function written by hand calls one function of the crate**, and does nothing that the test should have done. Its documentation ends with a line
  `By hand: <gap>.`, and `docs/coverage.md` counts them: a green test over many of them proves less than one over `expose`.
- Read the notes of `cargo blood build`: they say for every method left out why. In Blood, `value.method()` only says that there is no such
  method, but `crate.Type.method(value)` says the driver's reason.
- What the tests need besides the crate (another hasher, rayon) is a dependency of the bridge.
- A build takes minutes of processor time. Collect what the next file of tests needs, then build once.

## Porting, step by step

1. `port.toml` and `just port-list`. Look into `upstream.tests`: which files, how many tests, what is called most.
2. The first bridge: the public types with `expose`, no functions by hand. Read what is left out.
3. The largest file of unit tests, in the order of the source. Translate a whole file, run it, sort what remains into mistakes and gaps, build the bridge again once.
4. Doc tests last: they are many and small, and by then all the forms are known.
5. `exclusions.toml`, `gaps.toml`, `just port <crate>`, `just coverage`.
6. For everything that had to be built or mended in the bridge: its smallest case in `rust/`, as above. Then `just check`.
7. Read every translated test once more beside the Rust source, and look at the notes `Differs`. This finds what no tool finds.

**Mechanical:** the list, the frame of each file (`test "<id>" { provide { .. } { } }`), the names of files, the check, the coverage. **By a script in one go, then by
hand:** macros that make tests, doc tests with one or two lines. **Never mechanical:** what is a gap, and what a Blood programmer writes instead of an operator.

**How long it took** for `indexmap` (248 tests, one agent): reading and the first bridge 25 minutes, 230 translations 40 minutes, of these the 40 property tests 16 minutes with the search for a bug that they found,
gaps and exclusions 10 minutes. After the first bridge that is some 300 tests an hour, but it was a crate of small synchronous tests: expect a third of it where tests have
threads, time or a network. A build of the bridge from nothing takes 4 minutes of processor time: some six were needed.

**A large crate** (tokio has over 1,500 tests) is split by test file, never inside of one. First one agent makes the bridge, `support_tests.blood`, what has to be added to the table
below, and one file of each kind (unit, integration, doc), and lands them. Then each agent has its own files, 100 to 200 tests. What they share is the bridge, `exclusions.toml` and
`gaps.toml`: they add to the end of these and merge often. The check finds what two agents both did, or neither.

**Mistakes that translating agents make**, all of which happened:
- Another function that gives the same result: `map_from` instead of a loop of `insert`, another sort. The check for calls was written for this and found three.
- A gap is claimed where only the first attempt failed. Read the reason of the driver before writing a gap down, and search `gaps.toml` and the guide.
- A test moved to `pending/` with a typo in it: it is stopped, but not by its gap. `stops` finds it.
- An assertion inside a closure that never runs. Count the calls beside it and assert the count.
- `is .Some(_)` where Rust compares the value.
- A panic that is only asserted as "some panic": Rust's text belongs into the check if `should_panic(expected = ..)` has one.
- A name that the crate doesn't have (`crate.missing()`, a missing type) refuses the whole package. Write a missing function as a method, and put an empty private `struct`
  for a missing type at the top of the pending file.

## Rust's tests in Blood

| Rust | Blood |
|---|---|
| `#[test] fn name() { .. }` | `test "<id>" { provide { <crate>.Rust } { .. } }` |
| `let mut map = IndexMap::new();` | `let map = indexmap.IndexMap.new<u64, u64>()` and `defer map.release()`. A `let` can always change |
| `usize`, `usize::MAX` | `u64`, `<crate>_port.usize_max()`: on wasm32 a greater number doesn't reach Rust |
| `char`, `'a'..='z'` | `u32` with the literal `'a'`, `['a' + i for i in 0..26u32]` |
| `&str`, `String`, `s.clone()` | `str`; `.clone()` or `.to_owned()` where the call keeps it and the test needs it again |
| `f(&mut map)`, `map.f()` | `crate.f(mut map)`, `map.f()` |
| `assert_eq!(a, b)`, `assert!(c)` | `assert a == b`, `assert c`: one `assert` for each of Rust's. With `&&` they count as one, so join only what Rust joins |
| `assert!(c, "text")`, `panic!`, `unreachable!` | `std.test.assert_msg(c, "text")`, `std.test.fail_msg("text")` |
| `assert_ne!(map, other)`, `map == other` | `!map.eq(other)`, `map.eq(other)` |
| `assert_eq!(map.get(&k), Some(&v))` | `assert map.get(k) is .Some(found) && found == v` |
| `Some(..)` with a value that has to be moved | both sides as tuples: `(k, value(.Some(move v))) == (1, .Some(10))`. Behind `&&` the value isn't consumed on every path |
| `assert_eq!(f(), Ok(x))`, `is_err()` | `assert (try f()) == .Ok(x)`, `(try f()) is .Err(_)` |
| `.unwrap()` | `?` on a `Result`; on an `Option` `is .Some(x)` in an `assert` |
| `map[&key]`, `&map[1..3]`, `&a \| &b` | `map.index_k(key)`, `a.bitor(b)`: `traits = [Index, BitOr]` in the bridge. `&map[1..3]` is `map.index_range(.Included(1), .Excluded(3))`, if the slice has a name in the bridge |
| `IndexMap::from([(1, 2), (3, 4)])`, `collect`, `indexmap!{}` | `indexmap.IndexMap.from_iter<i32, i32>([(1, 2), (3, 4)])`: `traits = [FromIterator]` in the bridge |
| `iter.map(f).filter(g).collect::<Vec<_>>()` | `[f(x) for x in iter if g(x)]` |
| `iter.count()`, `.all(..)` on a range | `[() for _ in iter].len()`, `[i for i in 0..n].all({ i => .. })` |
| `(3..9).rev()` | `[11 - i for i in 3..9i32]`: a range has a type by its suffix, and `rev` gives `u64` |
| `itertools::assert_equal(a, b)`, `zip` | compare two lists; a counter, or `.next()` beside the loop |
| `match map.entry(k) { Occupied(e) => .. }` | `match map.entry(k).variant() { .Occupied(e) => .., .Vacant(e) => .. }` |
| `*map.get_mut(&k).unwrap() += 1`, `*entry.or_insert(0) += 1` | `map.get_mut(k)` gives a place: `.get()`, `.set(x)`, `.with({ mut v => v += 1 })`; one that isn't used up needs `.release()` |
| a closure returns a key that borrows | a function with an owned result, as `fn by_size(k: i32) -> (u32, i32)` |
| a closure with `\|(a, b)\|` | `{ pair => let (a, b) = pair; .. }` |
| `map.clone()` | `map.duplicate()` |
| `#[should_panic(expected = "text")]` | `assert <crate>_port.panicked({ => .. })?.contains("text")`, with `provide { std.test.TrapChild, std.os.Libc, <crate>.Rust }` |
| `quickcheck! { fn p(v: Vec<u8>) -> bool }` | `test "<id>" (seed: u64)` with `<crate>_port.quick(seed, { mut tape => .. })`: as many values as QuickCheck takes. `TestResult::discard` is `quick_or_discard`, `must_fail` is `must_fail` |
| `let x = option.unwrap()`, `panic!` if not | `let assert .Some(x) = option`: it counts as no assertion, as `unwrap` doesn't |
| `a == b` of two `Copy` objects of the crate, as keys | `a.eq(b)`. They are no keys of a Blood `Set`: compare sets of a number that stands for them |
| a value that counts how often it is dropped | a struct that holds a `std.sync.Shared<Atomic<u64>>`, with `impl std.Ends`, and `impl std.Duplicate` if Rust copies it (`CountDrop` in `slotmap/src/support_tests.blood`). The same gives a type that isn't `Clone` |
| `assert_eq!(map.get_mut(&k), Some(&mut v))` | a helper that compares and releases the place: `assert mut_eq(map.get_mut(k), v)` (`lru/src/support_tests.blood`) |
| a closure that returns a `Result` of any error type | `{ .. => .Err("no") }`; the call then gives a `std.Result` back, without `try` |
| a closure or a `drop` that panics in Blood's part | `assert <crate>_port.trapped({ => .. })?.contains("text")` (`arrayvec/src/support_tests.blood`): a trap is no panic of Rust's, and `panicked` doesn't take it |
| `Type<T, 4>`, `Type<T, 8>` | a macro in the bridge that makes an alias for each number, and a trait of the bridge for what is by hand, so that it is written once (`arrayvec/bridge`) |
| `assert!(Regex::new(x).is_err())`, where the other case is an object | a helper that takes the `std.Result` and ends what is in it: `assert regex_port.is_err(try regex.Regex.new(x))` (`regex/src/support_tests.blood`) |
| `builder.a(x).b(y).build()` | a line for each setter, which lends the builder again: `builder.a(x).release()` |
| a runner that the crate's tests get from another crate, with cases in files | the runner stays in the bridge and asks a closure of Blood, which does everything that the crate under test does (`regex/bridge/src/suite.rs`) |
| `HashMap`, `BTreeMap`, `HashSet` as a model | std's `Map` (`put`, `lookup`, `contains`, `entries`) and `Set` |
| `panic!()`, `unreachable!()` | `assert false`: it counts as no assertion, as `panic!` doesn't |
| an assertion on another thread | an `Atomic` inside a `std.sync.Shared` that the closure has as its state, asserted after the join: `std.test.Asserts` doesn't cross threads |
| the test's own `impl Trait for Type` | `impl` for the trait of Blood (`std.Eq`, `std.Hash`, `std.Ord`, `std.Show` for `Debug` and `Display`, `std.Default`, `std.Copy`) or `@derive(..)`; methods of the type are `pub fn Type.name(this: Type)` |
| `println!` | left out |

**What the tool does not see:** a weaker operand inside an `assert`, another input, a loop that runs less often. That is what step 7 is for.

What is missing in the table is added by the agent that finds it. `src/support_tests.blood` of `indexmap` has the helpers (`panicked`, `quick`, `quick_or_discard`, `must_fail`, `list`, `usize_max`):
copy it into the next port. A helper that calls the crate says so by its name, as its calls count for the test.

**On wasm32** the same tests run in one program, without processes: `panicked` and tests with `// needs threads` are left out there, and the run names them.

## The loop

1. **Port** (one agent for each crate, several for a large one, split by test file): bridge, translation, exclusions, gaps. No change of driver or compiler. What
   looks like a bug there is reported with the smallest program that shows it. The porter finds them because nobody else's tests come from outside.
2. **Consolidate**: gather the gaps of all crates, merge the ones that are the same, order them by tests unblocked and crates concerned.
3. **Build**: one agent for each gap or group of gaps that share a cause. It starts with the smallest case in `rust/`, changes the driver or the compiler, never a test's meaning, and moves
   the tests that now pass out of `pending/`. It also takes out the functions in the bridges that were written by hand for the gap: with `By hand` they are easy to find,
   and only without them does the port prove the bridge and not somebody's wrapper.
4. **Judge**, before the next round starts:
   - Soundness: an independent reviewer attacks what is new. Critical findings are fixed before anything is built on them.
   - Design: is each addition a general rule, or a special case for one crate? No crate's name in the driver, the compiler or `std`. What became
     redundant is removed. The design document says what the code does.
   - Speed: the benchmarks and the dev loop against the last round's numbers. What got slower is fixed or explained.
   - Faithfulness: a sample of translations, read against the Rust source by somebody who didn't write them.
5. Next round, or the next crate.

## When to stop on a gap

A gap is given up for now, with its evidence in `gaps.toml` and the condition under which it is worth another look, when
- every way that was found to support it is unsound, or
- it needs a change of the Blood language that isn't an extension, or
- two builders came back without progress, or
- it blocks few tests of one crate and needs machinery that nothing else would use.
A given-up gap costs nothing: its tests stay excluded and are counted openly.
