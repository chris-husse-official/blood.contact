# Borrowing

A Rust function that returns one of its arguments (`bridge/src/lib.rs`), called from Blood (`src/main.blood`). What it returns
is a view: Blood refuses a program that gives `name` away while `best` is still used (`refused/`).

`just example borrowing` builds, tests and runs it. By hand, with the compiler of this repository as `blood`:

```
cd bridge && ../../../target/release/cargo-blood blood build --out ../rust-out && cd ..
blood test --dev
blood run
```

`expected/main.txt` is what the program prints, the other files of `expected/` what the compiler says about those of `refused/`.
`just example borrowing accept` writes them anew.
