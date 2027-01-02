# serde

The crate `serde_json` (`bridge/`) writes a struct of Blood that derives `std.Serde` (`src/main.blood`).

`just example serde` builds, tests and runs it. By hand, with the compiler of this repository as `blood`:

```
cd bridge && ../../../target/release/cargo-blood blood build --out ../rust-out && cd ..
blood test --dev
blood run
```

`expected/main.txt` is what the program prints. The other files have the JSON of each state, and a test for each compares it with
what `serde_json` writes.
