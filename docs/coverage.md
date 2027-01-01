# Coverage

Made by `just coverage` from the directories of the crates, never by hand. How it is counted is in [porting.md](porting.md).

A test of the crate passes from Blood, or is stopped by a gap, or calls something private, or checks something that only Rust has, or is not for this target.

| Crate | Version | Tests | Pass | Gap | Internal | Rust only | Target | By hand |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| indexmap | 2.15.0 | 248 | 185 | 45 | 1 | 17 | 0 | 24 |

`By hand` counts the functions and types in the bridge that `blood::expose` does not make.

## Gaps

| Gap | Tests | By hand | What is missing |
|---|---:|---:|---|
| `unsized-object` | 42 | 0 | An exposed type needs a size: a slice type of the crate that only references lead to (`&Slice<K, V>`) stays out, with everything that returns one. |
| `borsh` | 2 | 0 | Values of Blood in a format that isn't serde's: `borsh::to_vec(&map)` for a map that holds them. |
| `equivalent` | 1 | 0 | A lookup by another type of Blood than that of the keys, by the crate's own `Equivalent` or std's `Borrow` (`Pair { .. }` for a tuple). |
| `const-generics` | 0 | 9 | Functions for an array of any length, as `get_disjoint_mut<const N: usize>([&K; N])`: by hand, one for each length. |
| `collect-borrows` | 0 | 6 | `collect` of an iterator whose items are borrows, where it can't be gone through one by one: rayon's `ParKeys`. By hand, as `cloned().collect()`. |
| `enum-of-objects` | 0 | 4 | An enum that borrows and has objects in its variants, as `Entry { Occupied(..), Vacant(..) }`: a `match` on it is a function written by hand for each variant. |
| `closure-in-type` | 0 | 2 | A type that holds the closure it was made with: `ExtractIf<'_, K, V, F>`. By hand, everything is taken out in one call. |
| `other-instances` | 0 | 2 | An operator between two types of the crate that differ in a parameter of Rust's: `a == b` with another hasher. |
| `borrowed-values` | 0 | 1 | A container of Blood's borrowed texts, as `IndexSet<&str>`: a type of its own for each such instance, filled by a function written by hand. |
