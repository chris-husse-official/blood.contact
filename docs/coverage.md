# Coverage

Made by `just coverage` from the directories of the crates, never by hand. How it is counted is in [porting.md](porting.md).

A test of the crate passes from Blood, or is stopped by a gap, or calls something private, or checks something that only Rust has, or is not for this target.

| Crate | Version | Tests | Pass | Gap | Internal | Rust only | Target | By hand |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| arrayvec | 0.7.9 | 113 | 96 | 8 | 2 | 7 | 0 | 15 |
| crossbeam-channel | 0.5.17 | 464 | 438 | 6 | 0 | 20 | 0 | 8 |
| dashmap | 6.2.1 | 66 | 65 | 0 | 1 | 0 | 0 | 5 |
| indexmap | 2.15.0 | 248 | 227 | 3 | 1 | 17 | 0 | 26 |
| lru | 0.18.5 | 105 | 93 | 9 | 0 | 3 | 0 | 0 |
| quick_cache | 0.6.24 | 58 | 46 | 2 | 10 | 0 | 0 | 24 |
| regex | 1.13.2 | 321 | 307 | 0 | 7 | 7 | 0 | 18 |
| ropey | 1.6.1 | 424 | 372 | 0 | 52 | 0 | 0 | 20 |
| slotmap | 1.1.1 | 205 | 177 | 26 | 1 | 1 | 0 | 58 |
| smallvec | 1.16.7 | 93 | 66 | 8 | 0 | 19 | 0 | 18 |

`By hand` counts the functions and types in the bridge that `blood::expose` does not make.

## Gaps

Here it counts those of all bridges, also of crates whose own tests are not ported.

| Gap | Tests | By hand | What is missing |
|---|---:|---:|---|
| `unsafe-functions` | 20 | 0 | Given up for now. Functions that Rust calls `unsafe`, as `get_unchecked`. |
| `ends-and-clone` | 12 | 0 | A value of Blood that says how it ends (`std.Ends`, as one that counts its ends does) and can be copied by Rust: `SlotMap<CountDrop>::clone`. |
| `own-type-in-bounds` | 6 | 0 | A type of Blood whose own field is a type of Rust's with the type itself as a parameter: `struct Link { next: Receiver<Link> }`, a channel that is sent through a channel. |
| `slices-that-change` | 5 | 1 | `&mut [T]` and `&mut [u64]` as a result: `values_as_mut_slice`, `as_mut_slice`, `deref_mut`. |
| `lists-of-objects` | 4 | 13 | Lists, slices and arrays of objects of Rust: `&[DefaultKey]`, `Vec<Object>`, `[Object; 2]`, and tuples of them as parameters. |
| `not-replaced` | 3 | 59 | Nothing is missing: `expose` can give these since a gap was closed, and the function by hand is still there. Ranges and other `impl Trait` parameters, `==`, `map[key]`, `From`, lists of pairs, and errors that hold a value of Blood. |
| `crate-serde` | 3 | 18 | Serde of a type of the crate: `serde_json::to_string(&map)`, and an object of Rust (a key) inside a value of Blood that Rust writes. By hand, one function for each type and direction. |
| `closure-in-type` | 3 | 3 | A type that holds the closure it was made with: `ExtractIf<'_, K, V, F>`. By hand, everything is taken out in one call. |
| `equivalent` | 3 | 1 | A lookup by another type of Blood than that of the keys, by the crate's own `Equivalent` or std's `Borrow` (`Pair { .. }` for a tuple). |
| `borsh` | 2 | 2 | Values of Blood in a format that isn't serde's: `borsh::to_vec(&map)` for a map that holds them. |
| `changed-by-a-thread` | 1 | 0 | `&mut` of an object in another thread, as a scoped thread of Rust's takes it. A thread of Blood can only be lent what does not change, and given what does not borrow. |
| `other-instances` | 0 | 50 | A type parameter that could be several types of the crate, and nothing says which: `a == b` with another hasher, `index.writer::<TantivyDocument>(bytes)`, `op.layer(layer)`, `col(name)` for `impl Into<Column>`. |
| `enum-of-objects` | 0 | 24 | An enum that borrows and has objects in its variants, as `Entry { Occupied(..), Vacant(..) }`: a `match` on it is a function written by hand for each variant. |
| `const-generics` | 0 | 22 | Functions for an array of any length, as `get_disjoint_mut<const N: usize>([&K; N])`: by hand, one for each length. |
| `crate-traits` | 0 | 16 | A type of Blood that has a trait of the crate's own, and functions with such a bound: a key type of one's own (`new_key_type!`), `K: Key`. By hand, a type in the bridge for each, and an alias of each generic type for each of them. |
| `trait-objects` | 0 | 15 | `&dyn Trait` and `Box<dyn Trait>` for a trait of the crate's own, with a type that Blood has as an object: `searcher.search(&dyn Query, ..)`, `Box<dyn Query>` out of a `TermQuery`, `Arc<dyn TableProvider>`, `dyn Array`. |
| `hidden` | 0 | 7 | What a crate has for its own tests, and hides from its documentation: `Rope::assert_integrity`, `RopeBuilder::_append_chunk`. |
| `collect-borrows` | 0 | 6 | `collect` of an iterator whose items are borrows, where it can't be gone through one by one: rayon's `ParKeys`. By hand, as `cloned().collect()`. |
| `generic-data` | 0 | 6 | An enum or a struct of public data with a type parameter: `EntryAction<T> { Retain(T), Remove, .. }` as the answer of a closure, or as an error, `SendTimeoutError<T>`. By hand, as a plain enum beside an `Option<T>`. |
| `clone-from` | 0 | 3 | `a.clone_from(&b)`, which keeps the memory that `a` has. By hand. |
| `deref-methods` | 0 | 3 | The methods of what a type of the crate derefs to, as `SmallVec::get`, which is the slice's. By hand, or `as_slice`, which lends all of it. |
| `object-in-error` | 0 | 3 | A `Result` whose error is an object: `get_value_or_guard_async` and `get_ref_or_guard` give the guard to insert the value as the error. By hand, as an enum of the crate's or as two options. |
| `opaque-results` | 0 | 3 | A method of a generic type that gives an `impl Iterator` with values of its parameters in it: `ReadOnlyView::iter`, `keys` and `values`. By hand, with a struct around the box. |
| `constants` | 0 | 2 | A `pub const` of a type that is an object, as tantivy's `TEXT` and `STRING`: a function by hand for each. |
| `lent-generic-object` | 0 | 2 | A reference to an object that has type parameters, from a function or for a closure: `Linker<T>` methods that return `&mut Self`, a host function with `&mut Caller<'_, T>`. |
| `linked-lifetimes` | 0 | 2 | A method that keeps a borrow in `self` for the lifetime of the type: `fn recv<T>(&mut self, r: &'a Receiver<T>)` of `Select<'a>`. By hand, as an object that keeps a clone of each. |
| `object-in-data` | 0 | 2 | A public struct that holds a type with private fields is an object as a whole, so Blood can neither read nor fill in its other fields: `WriteOptions { if_not_changed: Option<Metadata>, append: bool, .. }`. |
| `range-results` | 0 | 2 | A `Range<usize>` as a result, as `Match::range`. By hand, as a tuple of its start and its end. |
| `borrowed-operations` | 0 | 1 | The `start_` form of an `async` function whose result borrows from an argument, with `wait_timeout` and `cancel`. By hand, with the time limit in the bridge. |
| `borrowed-values` | 0 | 1 | A container of Blood's borrowed texts, as `IndexSet<&str>`: a type of its own for each such instance, filled by a function written by hand. |
| `code-before-main` | 0 | 1 | Code of a crate that runs before `main` (`#[ctor]`, `inventory::submit!`, `linkme`): it is not in the program, so services that make themselves known that way are missing. |
| `copy-lends` | 0 | 1 | A method of a `Copy` type of the crate that lends a part of it, as `ArrayString::as_str`. By hand, or `to_string`, which copies. |
| `debug-text` | 0 | 1 | `{:?}` of an object: `to_string` is there for `Display` alone. By hand. |
| `future-parameters` | 0 | 1 | A future as an argument: `get_or_insert_async(&key, async { .. })`. By hand, with a closure that the future calls. |
| `lists-of-texts` | 0 | 1 | A `&[String]` that Rust lends, as `RegexSet::patterns`. By hand, as a copy. |
| `object-beside-list` | 0 | 1 | A tuple with an object and data of any size in it, as `(Document, Vec<Diagnostic>)`, also in a `Result`: two functions, or a struct that is an object. |
| `types-of-rust` | 0 | 1 | A type of Rust's as an argument of a generic function of the crate: `never::<Instant>()`, where the result is known as `Clock`. By hand, one function for each type. |
