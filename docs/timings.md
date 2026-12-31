# Timings

2026-12-30, Xeon 6975P-C with 16 threads, load 7 to 11 from other work. Compiler and std store: `logs/blood-m1`,
`logs/std-m1` (`blood-fork` at `ad0372a`). Wall clock with process start.

## The loop: `just loop-time`

One line of a test in `e2e/geom` changes; then strict x64 `--dev` compiles and runs the package's 11 tests. The limit is
5 s.

| Run | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ms | 621 | 802 | 636 | 646 | 700 | 627 | 619 | 622 | 732 | 749 | 687 |

The same with `e2e/tokenize`, whose library has 37 MB: 654, 644 and 674 ms.

## One package at a time

Cold is an empty database, warm is a second run without a change. Tests that call Rust run every time. Two cold and two
warm runs each, for `shapes` with x64 three warm ones.

| ms | x64 `--dev` cold | warm | LLVM `--dev` cold | warm | LLVM `--release` cold | warm |
|---|---|---|---|---|---|---|
| geom | 1371 to 1386 | 504 to 507 | 610 to 612 | 279 to 282 | 529 to 532 | 205 to 206 |
| shapes | not measured | 550 to 615 | 608 to 612 | 276 to 287 | 537 to 548 | 201 to 203 |
| tokenize | 1490 to 1499 | 543 to 554 | 729 to 741 | 438 to 441 | 649 to 656 | 362 to 365 |

"Cold" LLVM runs still had the object cache of the user, which all databases share.

## Whole commands

| Command | Time |
|---|---|
| `just test`, warm | 0.8 to 1.6 s |
| `just full`, warm | 1.7 to 2.1 s |
| `just rust`, nothing changed | 0.6 s |
| `just blood` | 25 s |

## With `ropey`

2026-12-31, load 12 to 20 from other work. Compiler and std store: `logs/blood-m2`, `logs/std-m2` (`blood-fork` at
`66d9dd9`), the new defaults. The library of `e2e/rope` has 22.4 MB, that of `e2e/geom` 21.9 MB.

`e2e/rope` alone, two cold and two warm runs each:

| ms | cold | warm |
|---|---|---|
| x64 `--dev` | 1280 to 1307 | 465 to 470 |
| LLVM `--dev` | 562 to 584 | 280 |
| LLVM `--release` | 494 to 503 | 204 to 206 |

| Command | Time |
|---|---|
| `just test`, empty databases | 2.9 and 3.5 s |
| `just test`, warm | 0.7 s |
| `just rust`, nothing changed | 1.1 s |
| `just loop-time`, six runs | 628, 629, 646, 836, 1371 and 2684 ms |

## wasm32: `just wasm`

2026-12-31, load 20 to 30 from other work. `logs/blood-wasm2`, `logs/std-wasm2`. Six suites with 45 tests, two programs that trap
and a library for a page; each program is built twice, run in node, turned into C and run again.

| `just wasm` | Time |
|---|---|
| empty databases, all C compiled again, Rust libraries there | 9.3 s |
| nothing changed | 2.1 to 4.3 s |

Compiling the Rust libraries for wasm32 for the first time takes another 10 s, most of it `tiktoken-rs`.
