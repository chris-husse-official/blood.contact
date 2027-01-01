# Coverage

Made by `just coverage` from the directories of the crates, never by hand. How it is counted is in [porting.md](porting.md).

A test of the crate passes from Blood, or is stopped by a gap, or calls something private, or checks something that only Rust has, or is not for this target.

| Crate | Version | Tests | Pass | Gap | Internal | Rust only | Target | By hand |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| indexmap | 2.15.0 | 248 | 181 | 49 | 1 | 17 | 0 | 66 |
| slotmap | 1.1.1 | 205 | 177 | 26 | 1 | 1 | 0 | 58 |

`By hand` counts the functions and types in the bridge that `blood::expose` does not make.

## Gaps

| Gap | Tests | By hand | What is missing |
|---|---:|---:|---|
| `unsized-object` | 42 | 0 | An exposed type needs a size: a slice type of the crate that only references lead to (`&Slice<K, V>`) stays out, with everything that returns one. |
| `unsafe-functions` | 15 | 0 | Given up for now. Functions that Rust calls `unsafe`, as `get_unchecked`. |
| `lists-of-objects` | 4 | 0 | Lists, slices and arrays of objects of Rust: `&[DefaultKey]`, `Vec<Object>`, `[Object; 2]`, and tuples of them as parameters. |
| `crate-serde` | 3 | 13 | Serde of a type of the crate: `serde_json::to_string(&map)`, and an object of Rust (a key) inside a value of Blood that Rust writes. By hand, one function for each type and direction. |
| `ends-and-clone` | 3 | 0 | A value of Blood that says how it ends (`std.Ends`, as one that counts its ends does) and can be copied by Rust: `SlotMap<CountDrop>::clone`. |
| `borrowed-default` | 2 | 0 | `Iter::default()` and others that make a borrow from nothing: a result that borrows must borrow from a parameter. |
| `borsh` | 2 | 0 | Values of Blood in a format that isn't serde's: `borsh::to_vec(&map)` for a map that holds them. |
| `partial-order` | 2 | 0 | A value of Blood that has no order, as NaN, is in order for Rust: `is_sorted_by_key({ _ => std.f64.NAN })` says true. |
| `equivalent` | 1 | 0 | A lookup by another type of Blood than that of the keys, by the crate's own `Equivalent` or std's `Borrow` (`Pair { .. }` for a tuple). |
| `slices-that-change` | 1 | 0 | `&mut [T]` and `&mut [u64]` as a result: `values_as_mut_slice`, `as_mut_slice`, `deref_mut`. |
| `operators` | 0 | 26 | Rust's operators: `map[key]`, `map[index]`, `map[a..b]`, `&a | &b`, each a function written by hand. |
| `const-generics` | 0 | 19 | Functions for an array of any length, as `get_disjoint_mut<const N: usize>([&K; N])`: by hand, one for each length. |
| `trait-parameters` | 0 | 14 | Methods with a parameter `impl Trait` or `R: RangeBounds<usize>`, `I: IntoIterator<Item = T>`, and `collect` of a crate's own iterators. |
| `crate-traits` | 0 | 12 | A type of Blood that has a trait of the crate's own, and functions with such a bound: a key type of one's own (`new_key_type!`), `K: Key`. By hand, a type in the bridge for each, and an alias of each generic type for each of them. |
| `enum-of-objects` | 0 | 8 | An enum that borrows and has objects in its variants, as `Entry { Occupied(..), Vacant(..) }`: a `match` on it is a function written by hand for each variant. |
| `list-of-pairs` | 0 | 6 | Lists of tuples of a crate's type parameters, both ways: `IndexMap::from([(k, v)])`, `extend`, `collect` into pairs. By hand, with one list for each part. |
| `scalar-error` | 0 | 6 | A `Result` whose error is a number, as that of `binary_search`: the bridge wraps it into a struct. |
| `generic-traits` | 0 | 5 | Methods of a crate's own traits that have type parameters or are implemented for references: `RawEntryApiV1<K, V, S>`, `IntoParallelRefIterator`. |
| `conversions` | 0 | 4 | `From` between two of a crate's types, as `IndexedEntry::from(occupied)`: by hand. |
| `other-instances` | 0 | 4 | A method that takes the same type with other parameters: `a.append(&mut b)` or `a == b` with another hasher. |
| `closure-in-type` | 0 | 2 | A type that holds the closure it was made with: `ExtractIf<'_, K, V, F>`. By hand, everything is taken out in one call. |
| `std-collections` | 0 | 2 | `collect` into a collection of the crate, where the items are single values: by hand from a list. |
| `value-in-error` | 0 | 2 | An error that holds a value of Blood: `replace_index` gives back the key it could not use, as `Result<K, (usize, K)>`. |
| `borrowed-values` | 0 | 1 | A container of Blood's borrowed texts, as `IndexSet<&str>`: a type of its own for each such instance, filled by a function written by hand. |
