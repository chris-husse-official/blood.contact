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

## Measure again

```
just rust
just bench            # --release
just bench x64        # --dev
just bench release 500
just bench-net        # calls that wait
```

The last argument is the number of samples; more help on a busy machine. Compare two versions only by taking turns
between their programs (`target/e2e/speed-release.exe`), several times each, and by the minimum of each row.
