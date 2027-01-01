# Coverage

Made by `just coverage` from the directories of the crates, never by hand. How it is counted is in [porting.md](porting.md).

A test of the crate passes from Blood, or is stopped by a gap, or calls something private, or checks something that only Rust has, or is not for this target.

| Crate | Version | Tests | Pass | Gap | Internal | Rust only | Target | By hand |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| indexmap | 2.15.0 | 248 | 227 | 3 | 1 | 17 | 0 | 26 |

`By hand` counts the functions and types in the bridge that `blood::expose` does not make.

## Gaps

Here it counts those of all bridges, also of crates whose own tests are not ported.

| Gap | Tests | By hand | What is missing |
|---|---:|---:|---|
| `borsh` | 2 | 0 | Values of Blood in a format that isn't serde's: `borsh::to_vec(&map)` for a map that holds them. |
| `equivalent` | 1 | 0 | A lookup by another type of Blood than that of the keys, by the crate's own `Equivalent` or std's `Borrow` (`Pair { .. }` for a tuple). |
| `other-instances` | 0 | 49 | A type parameter that could be several types of the crate, and nothing says which: `a == b` with another hasher, `index.writer::<TantivyDocument>(bytes)`, `op.layer(layer)`, `col(name)` for `impl Into<Column>`. |
| `trait-objects` | 0 | 15 | `&dyn Trait` and `Box<dyn Trait>` for a trait of the crate's own, with a type that Blood has as an object: `searcher.search(&dyn Query, ..)`, `Box<dyn Query>` out of a `TermQuery`, `Arc<dyn TableProvider>`, `dyn Array`. |
| `lists-of-objects` | 0 | 13 | Lists, slices and arrays of objects of Rust: `&[DefaultKey]`, `Vec<Object>`, `[Object; 2]`, and tuples of them as parameters. |
| `const-generics` | 0 | 9 | Functions for an array of any length, as `get_disjoint_mut<const N: usize>([&K; N])`: by hand, one for each length. |
| `collect-borrows` | 0 | 6 | `collect` of an iterator whose items are borrows, where it can't be gone through one by one: rayon's `ParKeys`. By hand, as `cloned().collect()`. |
| `enum-of-objects` | 0 | 4 | An enum that borrows and has objects in its variants, as `Entry { Occupied(..), Vacant(..) }`: a `match` on it is a function written by hand for each variant. |
| `closure-in-type` | 0 | 2 | A type that holds the closure it was made with: `ExtractIf<'_, K, V, F>`. By hand, everything is taken out in one call. |
| `constants` | 0 | 2 | A `pub const` of a type that is an object, as tantivy's `TEXT` and `STRING`: a function by hand for each. |
| `lent-generic-object` | 0 | 2 | A reference to an object that has type parameters, from a function or for a closure: `Linker<T>` methods that return `&mut Self`, a host function with `&mut Caller<'_, T>`. |
| `object-in-data` | 0 | 2 | A public struct that holds a type with private fields is an object as a whole, so Blood can neither read nor fill in its other fields: `WriteOptions { if_not_changed: Option<Metadata>, append: bool, .. }`. |
| `borrowed-values` | 0 | 1 | A container of Blood's borrowed texts, as `IndexSet<&str>`: a type of its own for each such instance, filled by a function written by hand. |
| `code-before-main` | 0 | 1 | Code of a crate that runs before `main` (`#[ctor]`, `inventory::submit!`, `linkme`): it is not in the program, so services that make themselves known that way are missing. |
| `object-beside-list` | 0 | 1 | A tuple with an object and data of any size in it, as `(Document, Vec<Diagnostic>)`, also in a `Result`: two functions, or a struct that is an object. |
| `range-results` | 0 | 1 | A `Range<usize>` as a result, as `Match::range`. By hand, as a tuple of its start and its end. |
