# What a call into Rust costs

The goal: a call from Blood costs about what Rust pays for calling a function that is not inlined.

2026-12-31, Xeon 6975P-C with 16 threads, contract v3 (`schema_version` 6). The programs are `e2e/speed` and
`conformance/speed`, run by `just bench`. Nanoseconds per call. "Rust" is the same call made by Rust across a boundary that is not
inlined, "Blood" is `--release`, "dev" is `--dev` with the x64 backend.

| call | Rust | Blood | dev |
| --- | ---: | ---: | ---: |
| `getter: &self -> u64` | 0.5 | 0.5 | 6.3 |
| `&mut self -> ()` | 0.5 | 0.5 | 5.3 |
| `scalars -> f64` | 1.6 | 1.4 | 8.6 |
| `&mut self, Point -> ()` | 1.3 | 1.4 | 7.1 |
| `Point, Point -> Point` | 0.6 | 2.1 | 14.4 |
| `&self, f64 -> enum` | 0.8 | 1.2 | 12.6 |
| `-> Option<Point>` | 0.8 | 2.1 | 21.8 |
| `-> Result<f64, E>, ok` | 1.0 | 2.1 | 22.4 |
| `-> Result<f64, E>, err` | 0.8 | 0.9 | 31.7 |
| `&str (12 B) -> u64` | 0.4 | 0.8 | 10.3 |
| `&str (1 KB) -> u64` | 0.4 | 0.8 | 11.5 |
| `&self -> &str` | 0.3 | 1.0 | 10.3 |
| `-> String, 0 B` | 1.8 | 3.1 | 14.0 |
| `-> String, 16 B` | 22.8 | 25.1 | 43.4 |
| `-> String, 10,000 B` | 102.5 | 109.8 | 171.7 |
| `-> Vec<u32>, 0` | 1.5 | 1.6 | 14.6 |
| `-> Vec<u32>, 16` | 11.2 | 20.9 | 103.1 |
| `-> Vec<u32>, 10,000` | 343.4 | 353.5 | 414.1 |
| `object: new and drop` | 20.7 | 25.4 | 116.6 |
| `object of 3464 B` | 39.7 | 43.5 | 116.7 |
| `-> Option<object>, None` | 6.2 | 6.4 | 96.6 |
| `-> Option<object>, Some` | 20.8 | 25.5 | 121.1 |
| `Option<object> as an argument, None` | 0.8 | 5.9 | 88.8 |
| `ropey: insert` | 65.6 | 68.0 | 78.3 |
| `ropey: len_chars` | 2.3 | 2.5 | 8.1 |
| `ropey: slice, len_chars` | 123.6 | 125.3 | 171.4 |
| `tiktoken: 83 B -> 20 tokens` | 3256.9 | 3257.7 | 3544.4 |

How far to trust them: the machine was not idle, but nearly, with a load of 4 to 7 on its 16 threads. Each number is the minimum
over 45 runs of the program (30 for dev), and each run is itself the minimum of 60 samples. A hundred runs at loads of 2 to 22 gave
the same. Differences under 1 ns, or under 5 % in the slow rows, mean nothing. There are no instruction counts: this machine does
not let users read the hardware counters (`perf_event_paranoid` is 4).

## A loop over what Rust lends

`for m in regex.find_iter(text)`, 20,000,000 matches, nanoseconds per match, the minimum of 20 rounds, contract v3. Rust
has the same loop; its `next` may be inlined, and Blood's call is not.

| what the loop does with a match | Rust | Blood before | Blood |
| --- | ---: | ---: | ---: |
| only count it | 6.8 | 15.8 | 15.5 |
| `m.end()` | 16.1 | 22.8 | 15.8 |
| `m.as_str()` | 16.9 | 26.4 | 16.5 |

Before, a `Match` was passed as an address: see "Inline `Copy` types" in the design. Rust is
faster at counting because it can build `next` into the loop and leave out what the loop does not use.

## Rust's containers with values of Blood

`just bench-generic`: 100,000 values, nanoseconds for each to put it in and to get it (`pop` for the queue and the heap), the
minimum of 40 rounds, at a load of 4. `Item` is a number and a text with a buffer. "Any" is the instance that takes every
type of Blood; "exact" is the one that `#[blood::expose(exact = [u64])]` adds for this type. "Rust" does the same with a struct of
its own, and may build the calls into its loop.

| | put: Rust | any | exact | get: Rust | any | exact |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `IndexMap<u64, u64>` | 26.4 | 40.0 | 30.3 | 16.2 | 23.4 | 19.6 |
| `IndexMap<str, Item>` | 44.3 | 57 to 60 | | 33.3 | 37.7 | |
| `VecDeque<u64>` | 0.7 | 6.9 | 2.8 | 0.6 | 2.4 | 2.2 |
| `VecDeque<Item>` | 3.6 | 10.6 | | 5.7 | 13.0 | |
| `BinaryHeap<u64>` | 3.7 | 16.8 | 6.5 | 37 | 73 | 37 |
| Blood's own `Map<u64, u64>` | | 10.8 | | | 4.9 | |
| Blood's own `Map<str, Item>` | | 37.3 | | | 37.5 | |

- With any type, each comparison, hash and drop is a call into Blood, and a heap does little else.
- An exact number costs what the call itself costs: a heap of `u64` pops as fast as in Rust.
- `IndexMap<str, Item>` took 78 and 58 before. Rust read a key with one wide load right after Blood had written it with several narrow
  stores, and the CPU waits for all of them then. Now Rust reads word by word. A value on its way back was the same the other way round, 22
  for the queue of `Item`: `cargo blood build` now compiles the crate for the CPU of the program (`x86-64-v3`, or what `BLOOD_CPU` says), so
  both sides move with the same width.
- What is left in a `put` is mostly memory: a value of 4 words has room for 8, and the address of its glue. A size of 4 words would save 7 ns
  with 100,000 values and none with 1,000, and give 16 instances of a map instead of 9. Not done.
- An exact number has a price when the library is built, almost all of it in LLVM. `conformance/generic` has several types with two parameters and
  all their methods: 13 s without exact numbers, 23 s if a map of all methods asks for two, and 36 s when they held for the whole library.
  Now they hold where they are asked for and where such values can go: 15 s. `methods = [..]` in the mark helps as well.
- A map with texts as keys copies nothing. It asks Blood for the hash and for the comparison.
- A channel costs what it costs in Rust. A struct with a text through two channels and a task of tokio, 64 at a time (the last row
  of `just bench-net`): 481 ns in Rust, 515 ns in Blood.

`just bench-containers`: lists of 100,000 values, nanoseconds for each value, at a load of 3 to 7. "Rust" passes a list of its own.

| | Rust: `u64` | Blood, exact | Rust: `Item` | Blood |
| --- | ---: | ---: | ---: | ---: |
| `Vec<T>` there, `Vec<T>` back | 0 | 0.3 | 0 | 6.9 |
| `&[T]`, one value is looked at | 0 | 0 | 0 | 3.4 |
| `&mut Vec<T>`, no change | 0 | 0.3 | 0 | 6.9 |
| `par_sort` of a `&mut [T]` (rayon) | 5.0 | 4.6 | 6.7 | 27 |

- In Rust each value of Blood's has the address of its glue in front, so Rust needs a list of its own: 3.4 ns for each value and way,
  all in one call. Most of it is memory that nobody has touched before; for lists of 100 values it is 1 to 2 ns.
- Exact numbers are the same bytes on both sides. A slice stays where it is, and only a whole `Vec<u64>` that Rust takes over is copied.
- What sorts and searches costs more than the move: each comparison is a call into Blood.

## A closure of Blood that Rust calls

The time of each row as a whole, the minimum of 45 runs with 60 samples each, at a load of 4 to 7. "Rust" calls a closure of
its own through a pointer (`&mut dyn FnMut`), as it has to call Blood's; "Rust, inlined" builds it into the loop.

| | Rust | Blood | dev | Rust, inlined |
| --- | ---: | ---: | ---: | ---: |
| 1,000 calls of `i => i ^ 5` | 1.03 µs | 1.03 µs | 13.6 µs | 0.17 µs |
| `sort_by_key` of 100,000 numbers | 4.18 ms | 4.21 ms | 50 ms | 1.34 ms |
| `Vec::retain` of 100,000 numbers | 0.18 ms | 0.21 ms | 1.67 ms | 0.07 ms |
| `Regex::replace_all`, 1,000 matches, a text for each | 71.2 µs | 75.4 µs | 114.7 µs | 71.1 µs |
| 1,000 calls of a closure that Rust keeps | 1.03 to 1.29 µs | 3.6 µs | 25.6 µs | |

- A call of Blood's closure costs what one of Rust's own behind a pointer costs. The imported function is built into its caller, so
  the callback knows the closure and holds its body. It looks at what the thread keeps for Blood only for changes since its entry.
- A function whose closure gets a `mut` (`each_mut`, `retain_mut`) is not built into its caller, so each call goes through a second
  pointer. The same is true of a closure that Rust keeps: about 2.5 ns more for each call.
- Rust can build its own closures into the loop, which it cannot do with Blood's. To sort many numbers by a simple key,
  sort in Blood.
- A closure for the time of a call allocates nothing (`closures_allocate_nothing` in `e2e/speed`). One that Rust keeps
  is one `Box` in Rust, or an `Arc` if Rust clones it.

## What is left

- **A result with a second word** (`Option`, `Result`, two numbers), 1 to 1.5 ns: the word goes through memory.
- **A short list**, 10 ns for 16 elements: Blood makes its own block, copies, and frees Rust's. Blocks up to 4 KB come from Blood's
  own lists of free blocks, where a block of Rust's does not fit. Above that it keeps Rust's block and copies nothing.
- **An object**, 4 to 5 ns: one box in Blood. An `Option` of one has the box also when it is `None`: 0.2 ns as a result, 5 ns as an
  argument. A place on the stack instead would make `Some` slower.
- **Dev**, 5 to 30 ns for a small call: the backend does not inline or optimize the code around it. The Rust
  library itself is always built with optimization.

## What a call allocates in Blood

Exact, and the same on every machine, so these are tests: `borrows_allocate_nothing` in `rust/src/lend`, which the gates run,
`e2e/speed/src/speed_tests.blood` (`just port speed`) and `values_and_keys_allocate_nothing` in `e2e/generic` (`just port generic`).

| Argument or result | Allocations |
| --- | ---: |
| numbers, plain structs and enums, `Option`, `Result`, `&str` in or out | 0 |
| `String` up to 23 bytes | 0 |
| longer `String` | 1 |
| `Vec`, empty | 0 |
| `Vec`, not empty | 1 |
| object, also an absent one in an `Option` | 1 |
| what Rust lends, a value that a container gives back or a key to look for | 0 |
| a loop over an iterator of Rust's | 1 for the loop |
| a closure for the time of the call | 0 |

## From an edit to the verdict

`blood test --dev` with the x64 backend and without its LLVM companion (`BLOOD_DEV_STRICT=1`), wall time and CPU time of the
command. `sql` is the hard case: the syntax tree of `sqlparser` has 570 types that contain each other.

| what changed | suite | time | CPU | load |
| --- | --- | ---: | ---: | ---: |
| the body of a function or test | `calls` | 0.26 s | 0.12 s | 6 to 10 |
| a constant | `sql` | 1.05 s | 0.65 s | 3 to 10 |
| a new test | `sql` | 1.1 to 1.2 s | 0.7 to 0.8 s | 10 to 24 |
| the name of a test | `sql` | 1.1 s | | 10 to 24 |
| a new test | `calls` | 0.9 to 1.0 s | 2.8 s | 6 to 10 |
| nothing is there yet | `sql` | 20 to 22 s | 94 s | 3 to 7 |

- `just loop-time` fails if an edit or a new test in `geom` takes more than 1.5 s.
- In `calls`, with more than 30 tests, a new one checks the whole package again, which is most of the 2.8 s. In `sql`, with 7, it does
  not. Why is not known yet.
- A new name for a struct or enum in the signature of a function is still a build from nothing. One for an error in `fails` is not.

## Lists of texts and trees

2026-12-31, at a load of 7 to 17, the least of 30 runs, nanoseconds for each element, or for each of the 76,177 values in 1 MB of JSON. Older than the other tables, made before closures
and generic types came, and no recipe repeats it: read it for the order of magnitude.

| | Rust alone | Blood | dev |
| --- | ---: | ---: | ---: |
| `-> Vec<String>` | 24.2 | 34.2 | 63.5 |
| `-> Vec<Item>`, with a `String` in each | 24.3 | 38.3 | 78.6 |
| `&str -> serde_json::Value` | 94.4 | 163.6 | 379.4 |
| `&[Point]` | 0.6 | 0.6 | 0.6 |
| `&[String]` | 0.5 | 32.4 | 50.6 |
| `&[Item]` | 1.5 | 41.9 | 68.6 |
| `&serde_json::Value -> String` | 17.3 | 111.0 | 196.4 |

Rust gets a copy of an argument, so `&[String]` includes making all the `String`s. Blood's own `std.json` reads the same 1 MB at 33.3 and writes it at 13.1 per value.

## Waiting for Rust

Calls of `async` functions and started operations of `e2e/net`, on tokio's runtime with 16 threads, next to the same in
Rust with the same runtime. Nanoseconds per call, the minimum of 40 samples, at a load of 50 on the same machine.

| what Blood does | Rust | Blood | Rust | Blood, in a task of its pool |
| --- | ---: | ---: | ---: | ---: |
| call, ready at once | 93 | 97 | 95 | 168 |
| call, waits for the runtime once | 113 | 116 | 107 | 173 |
| start and wait, one by one | 6307 | 4684 | 5045 | 4723 |
| start and cancel | 298 | 326 | 287 | 390 |
| start 10,000, then wait for all | 528 | 561 | 530 | 652 |
| the same, with Rust in one task | 332 | | 287 | |

- A call costs what `Runtime::block_on` costs. In a pool, 70 ns more: the thread gives its place to another one before
  it waits, and takes it back after.
- An operation costs two allocations in Rust, one of them tokio's own. Waiting right after the start takes some
  microseconds in both languages: another thread has to wake up.
- A program that is one task of the runtime can start and wait without leaving it, which Blood cannot.

What a program that waits for several things does (`just bench-aio`, crate `conformance/aio`), at a load of 10 to 20, the minimum of 20
samples. Three runs differed by up to 20 % in the rows with a server.

| what Blood does | Rust | Blood | Blood, in a task of its pool |
| --- | ---: | ---: | ---: |
| a call that does not wait, with `blood::enter` | 1.0 | 2.7 | 2.0 |
| a call that waits, ready at once | 123 | 134 | 189 |
| one of two operations, ready at once: `select!`, `start_` and `wait_any` | 200 | 117 | 173 |
| a number through a channel | 256 | 292 | 394 |
| 64 bytes to a server and back | 12,600 | 12,100 | 12,200 |
| the same, with a way to stop: `select!`, `start_read_exact` and `wait_any` | 12,600 | 15,400 | 15,600 |
| 64 KB to a server and back | 47,000 | 44,000 | 57,000 |

- A buffer or a socket is moved into an operation and back, not copied.
- An operation that has to wait is a task of the runtime, which wakes Blood's thread when it ends. That is one more
  thread to wake than in Rust's `select!`, 1 to 3 µs, and now and then much more on a busy machine (one run in three had 33 µs).
- An operation that is ready at once needs no task.

An HTTP server (`just demo-server`): axum with handlers of Blood's next to the same program in Rust, 64 connections with one request at a
time each, eight threads for the server and eight for what asks it, the best of 3 rounds at a load of 11.

| requests per second | Rust | Blood |
| --- | ---: | ---: |
| `GET /`, a text | 420,000 | 388,000 |
| `GET /notes/0`, JSON from a list behind a lock | 382,000 | 333,000 |
| `POST /notes`, JSON in and out | 386,000 | 353,000 |
| CPU time of the server itself for a request | 5.2 µs | 6.2 µs |
| CPU time of the kernel for a request | 7.2 µs | 7.3 µs |

## On wasm32

The same program for `wasm32-wasip1`, in node 24 and through wasm2c and clang `-O2`; "Rust" is the call made by Rust on the
same machine. Nanoseconds per call, the least of two runs, at a load of 20 to 30, so older than the first table and less exact.

| call | native: Rust | Blood | node: Rust | Blood | wasm2c: Rust | Blood |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `getter: &self -> u64` | 0.5 | 0.5 | 0.3 | 2.2 | 0.7 | 1.5 |
| `&mut self, Point -> ()` | 1.3 | 1.4 | 2.7 | 3.2 | 2.0 | 2.5 |
| `-> Option<Point>` | 0.8 | 2.1 | 2.3 | 8.0 | 2.2 | 5.9 |
| `-> Result<f64, E>, ok` | 1.0 | 2.1 | 2.2 | 8.4 | 1.9 | 5.9 |
| `&str (12 B) -> u64` | 0.4 | 0.8 | 0.5 | 7.6 | 0.8 | 5.1 |
| `-> String, 16 B` | 23.6 | 26.5 | 34.9 | 39.8 | 25.6 | 30.9 |
| `-> String, 10,000 B` | 104.0 | 110.4 | 107.0 | 133.9 | 91.4 | 108.9 |
| `-> Vec<u32>, 10,000` | 344.3 | 350.4 | 674.1 | 830.3 | 775.2 | 835.8 |
| `object: new and drop` | 20.4 | 26.4 | 27.4 | 45.6 | 26.4 | 38.7 |
| `ropey: insert` | 65.6 | 68.0 | 115.8 | 113.7 | 101.2 | 101.3 |
| `tiktoken: 83 B -> 20 tokens` | 3305 | 3311 | 4892 | 4880 | 5599 | 5607 |

- A small call costs 2 to 8 ns: a `Reply` comes back through memory there, as wasm functions return one value.
- Calls of Rust do not open Blood's guard against calls from outside, because Rust calls nothing back. With it, each cost
  2 ns more. A `Vec` of 10,000 numbers took 1959 ns before Blood kept Rust's block there.
- SIMD in the Rust library (`RUSTFLAGS="-C target-feature=+simd128" cargo blood build --target ..`) made ropey 10 % faster
  and nothing else. It is off, and wasm2c needs the headers of `simde` for it.

Sizes of the `.wasm` files with `--release`, everything included: a program that says hello 22 KB, the tests of `geom` 63 KB, of `shapes`
107 KB, of `rope` 200 KB, of `threads` 232 KB, of `tokenize` 3.2 MB, nearly all of it the vocabulary. A library for a page that uses
texts, lists and objects of `shapes` has 21 KB and imports nothing.

## Measure again

```
just rust
just bench            # --release
just bench x64        # --dev
just bench release 500
just bench-net        # calls that wait, and channels
just bench-aio        # sockets, and waiting for one of several
just demo-server      # requests per second of an HTTP server
just bench-generic    # values of Blood in Rust's containers
just bench-containers # lists of values of Blood
just bench-formats    # JSON to and from Blood's structs
just loop-time        # from an edit to the verdict
just bench-wasm       # in node and through wasm2c
```

The last argument is the number of samples; more help on a busy machine. Compare two versions only by taking turns
between their programs (`target/e2e/<compiler>/speed-release.exe`), several times each, and by the minimum of each row.
