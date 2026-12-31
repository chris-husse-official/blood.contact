# What a call into Rust costs

The goal: a call from Blood costs about what Rust pays for calling a function that is not inlined.

2026-12-31, Xeon 6975P-C with 16 threads. "Before" is contract v1 (driver at `98f6892`, `blood-fork` at `5318867`),
"after" is contract v2 (two-register results, plain arguments as words, buffers handed over; see §2 of the design).
Both ran the same source, `e2e/speed` and `conformance/speed`.

Nanoseconds per call. "Rust" is the same call made by Rust across a boundary that is not inlined. "Dev" is `--dev` with
the x64 backend, the other columns are `--release`.

| call | Rust | before | after | dev before | dev after |
| --- | ---: | ---: | ---: | ---: | ---: |
| `getter: &self -> u64` | 0.5 | 0.5 | 0.5 | 7.6 | 7.4 |
| `&mut self -> ()` | 0.5 | 1.0 | 0.5 | 6.8 | 5.7 |
| `scalars -> f64` | 1.6 | 1.4 | 1.4 | 10.5 | 9.5 |
| `&mut self, Point -> ()` | 1.3 | 7.2 | 1.7 | 15.6 | 7.2 |
| `Point, Point -> Point` | 0.6 | 8.8 | 2.3 | 26.2 | 15.6 |
| `&self, f64 -> enum` | 0.8 | 1.3 | 1.2 | 13.8 | 13.2 |
| `-> Option<Point>` | 0.8 | 2.1 | 2.1 | 20.4 | 22.2 |
| `-> Result<f64, E>, ok` | 1.0 | 2.1 | 2.3 | 21.8 | 23.2 |
| `-> Result<f64, E>, err` | 0.8 | 0.9 | 1.0 | 30.3 | 32.5 |
| `&str (12 B) -> u64` | 0.4 | 0.8 | 0.8 | 11.5 | 11.0 |
| `&str (1 KB) -> u64` | 0.4 | 0.8 | 0.8 | 15.8 | 13.7 |
| `&self -> &str` | 0.3 | 1.2 | 1.1 | 10.8 | 10.7 |
| `-> String, 0 B` | 1.8 | 10.2 | 3.6 | 45.9 | 17.4 |
| `-> String, 16 B` | 23.2 | 39.8 | 29.0 | 133.1 | 58.2 |
| `-> String, 10,000 B` | 102.8 | 289.4 | 110.8 | 5854.5 | 173.5 |
| `-> Vec<u32>, 0` | 1.5 | 7.2 | 1.8 | 26.2 | 15.3 |
| `-> Vec<u32>, 16` | 11.5 | 22.4 | 22.0 | 103.9 | 101.4 |
| `-> Vec<u32>, 10,000` | 349.5 | 2084.5 | 396.2 | 6787.6 | 427.1 |
| `object: new and drop` | 20.6 | 25.8 | 26.1 | 125.6 | 124.7 |
| `object of 3464 B` | 40.1 | 65.0 | 49.4 | 445.3 | 116.1 |
| `ropey: insert` | 65.2 | 67.9 | 71.3 | 81.7 | 78.3 |
| `ropey: len_chars` | 2.6 | 2.6 | 3.1 | 9.7 | 8.2 |
| `ropey: slice, len_chars` | 123.7 | 126.1 | 126.0 | 172.2 | 172.7 |
| `tiktoken: 83 B -> 20 tokens` | 3288.6 | 3373.1 | 3312.3 | 3603.1 | 3603.1 |

How far to trust them: the machine was shared, with a load of 30 to 45, and its clock moves between two speeds that are
40 % apart. Each number is the minimum over 58 runs of the program (28 for dev), before and after taking turns, and each
run is itself the minimum of 60 samples. Differences under 1 ns, or under 10 % in the slow rows, mean nothing. There are
no instruction counts: this machine does not let users read the hardware counters (`perf_event_paranoid` is 4).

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
- An exact number has a price when the library is built, almost all of it in LLVM. `conformance/generic` has six maps with two parameters and
  all their methods: 13 s without exact numbers, 23 s if a map of all methods asks for two, and 36 s when they held for the whole library.
  Now they hold where they are asked for and where such values can go: 15 s. `methods = [..]` in the mark helps as well.
- A map with texts as keys copies nothing. It asks Blood for the hash and for the comparison.
- A channel costs what it costs in Rust. A struct with a text through two channels and a task of tokio, 64 at a time (the last row
  of `just bench-net`): 481 ns in Rust, 515 ns in Blood.

`just bench-containers`: lists of 100,000 values, nanoseconds for each value, at a load of 16. "Rust" passes a list of its own.

| | Rust: `u64` | Blood, exact | Rust: `Item` | Blood |
| --- | ---: | ---: | ---: | ---: |
| `Vec<T>` there, `Vec<T>` back | 0 | 0.3 | 0 | 6.8 |
| `&[T]`, one value is looked at | 0 | 0 | 0 | 3.4 |
| `&mut Vec<T>`, no change | 0 | 0.3 | 0 | 6.8 |
| `par_sort` of a `&mut [T]` (rayon) | 5.0 | 4.6 | 6.5 | 27 |

- In Rust each value of Blood's has the address of its glue in front, so Rust needs a list of its own: 3.4 ns for each value and way,
  all in one call. Most of it is memory that nobody has touched before; for lists of 100 values it is 1 to 2 ns.
- Exact numbers are the same bytes on both sides. A slice stays where it is, and only a whole `Vec<u64>` that Rust takes over is copied.
- What sorts and searches costs more than the move: each comparison is a call into Blood.

## A closure of Blood that Rust calls

The time of each row as a whole, the minimum of 80 samples at a load of 15 to 20, contract v3. "Rust" calls a closure of
its own through a pointer (`&mut dyn FnMut`), as it has to call Blood's; "Rust, inlined" builds it into the loop.

| | Rust | Blood before | Blood | dev | Rust, inlined |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1,000 calls of `i => i ^ 5` | 1.0 to 1.3 µs | 5.4 µs | 3.1 µs | 14 to 18 µs | 0.2 µs |
| `sort_by_key` of 100,000 numbers | 4.2 ms | 23.0 ms | 11.7 ms | 50 to 63 ms | 1.3 ms |
| `Vec::retain` of 100,000 numbers | 0.20 ms | 0.66 ms | 0.38 ms | 1.7 to 2.1 ms | 0.06 ms |
| `Regex::replace_all`, 1,000 matches, a text for each | 71 µs | 78 µs | 77 µs | 114 µs | 72 µs |
| 1,000 calls of a closure that Rust keeps | 1.0 µs | | 3.6 µs | 26 to 29 µs | |

- A call of Blood's closure costs about 2 ns more than one of Rust's own behind a pointer. The callback saves and restores
  what the thread keeps for Blood (whether a task may be interrupted, and how far the scratch arena is used), and it
  reaches the closure through a second pointer.
- "Before", it called two functions of the runtime each time to find that there was nothing to drop. Now it looks first.
- Rust can build its own closures into the loop, which it cannot do with Blood's. To sort many numbers by a simple key,
  sort in Blood.
- A closure for the time of a call allocates nothing (`closures_allocate_nothing` in `e2e/speed`). One that Rust keeps
  is one `Box` in Rust, or an `Arc` if Rust clones it.

## What is left

- **A result with a second word**, about 1 ns: the word goes through memory. `Option` and `Result` did not get faster,
  and in dev they are 1 to 2 ns slower than before.
- **A short list**, 10 ns for 16 elements: Blood makes its own block, copies, and frees Rust's. Above 4 KB it keeps
  Rust's block and copies nothing; 10,000 numbers cost about 45 ns more than in Rust, 10,000 bytes of text 10 ns.
- **An object**, 5 to 10 ns: one box in Blood.
- **Dev**, 5 to 30 ns for a small call: the backend does not inline or optimize the code around it. The Rust
  library itself is always built with optimization.

## What a call allocates in Blood

Exact, and the same on every machine, so these are tests (`e2e/speed/src/speed_tests.blood`, part of `just test`):

| Result | Allocations |
| --- | ---: |
| numbers, plain structs and enums, `Option`, `Result`, `&str` in or out | 0 |
| `String` up to 23 bytes | 0 |
| longer `String` | 1 |
| `Vec`, empty | 0 |
| `Vec`, not empty | 1 |
| object | 1 |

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
same machine. Nanoseconds per call, the least of two runs, at a load of 20 to 30.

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
just bench-wasm       # in node and through wasm2c
```

The last argument is the number of samples; more help on a busy machine. Compare two versions only by taking turns
between their programs (`target/e2e/speed-release.exe`), several times each, and by the minimum of each row.
