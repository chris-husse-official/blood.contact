# Coverage

Made by `just coverage` from the directories of the crates, never by hand. How it is counted is in [add-crate.md](add-crate.md).

A test of the crate passes from Blood, or is stopped by a gap, or calls something private, or checks something that only Rust has, or is not for this target.

| Crate | Version | Tests | Pass | Gap | Internal | Rust only | Target | By hand |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| arrayvec | 0.7.9 | 113 | 101 | 3 | 2 | 7 | 0 | 5 |
| crossbeam-channel | 0.5.17 | 464 | 438 | 6 | 0 | 20 | 0 | 0 |
| dashmap | 6.2.1 | 66 | 65 | 0 | 1 | 0 | 0 | 0 |
| indexmap | 2.15.0 | 248 | 228 | 2 | 1 | 17 | 0 | 2 |
| lru | 0.18.5 | 105 | 101 | 1 | 0 | 3 | 0 | 0 |
| petgraph | 0.8.3 | 422 | 416 | 0 | 6 | 0 | 0 | 155 |
| quick_cache | 0.6.24 | 58 | 48 | 0 | 10 | 0 | 0 | 0 |
| regex | 1.13.2 | 321 | 307 | 0 | 7 | 7 | 0 | 3 |
| ropey | 1.6.1 | 424 | 372 | 0 | 52 | 0 | 0 | 4 |
| slotmap | 1.1.1 | 205 | 200 | 3 | 1 | 1 | 0 | 15 |
| smallvec | 1.16.7 | 93 | 73 | 1 | 0 | 19 | 0 | 5 |

`By hand` counts the functions and types in the bridge that `blood::expose` does not make.

## Gaps

Here it counts those of all bridges, also of crates whose own tests are not ported.

| Gap | Tests | By hand | What is missing |
|---|---:|---:|---|
| `own-type-in-bounds` | 6 | 0 | A type of Blood whose own field is a type of Rust's with the type itself as a parameter: `struct Link { next: Receiver<Link> }`, a channel that is sent through a channel. |
| `crate-serde` | 3 | 5 | An object of Rust (a key) inside a value of Blood that Rust writes. For the object by itself the mark makes a function: `with = [to_json(T = Map)]`. |
| `borsh` | 3 | 2 | A function that asks more of the values in a container than the container's type does: `borsh::to_vec(&map)` for an `IndexMap<K, V>`, which takes values without `BorshSerialize`, or `{:?}` of an iterator over values that need no `Debug`. |
| `uninitialized` | 2 | 0 | Memory that has no value yet: `&mut [MaybeUninit<T>]` of `spare_capacity_mut`, and `MaybeUninit<[T; N]>` as a parameter. |
| `arrays-of-ends` | 1 | 0 | The values out of an array of a fixed length, `[T; 3]`, when each has to be ended: `into_inner` of an `ArrayVec` of values that count their ends. |
| `changed-by-a-thread` | 1 | 0 | `&mut` of an object in another thread, as a scoped thread of Rust's takes it. A thread of Blood can only be lent what does not change, and given what does not borrow. |
| `functions-by-trait` | 0 | 129 | A function of the crate for all types that have a trait of its own, for a type with parameters: `dijkstra<G: IntoEdges>(graph: G, ..)` for `&DiGraph<N, E>`. The mark can pick such a type by now, `with = [kosaraju_scc(G = &DiGraph)]`, and petgraph's bridge has not been changed to it. By hand, a trait in the bridge with a method for each function. |
| `other-instances` | 0 | 47 | A type parameter that could be several types, where the mark `with = [writer(D = TantivyDocument)]` does not help: the bound has a lifetime that is not the one of an argument (`V: Value<'a>`), or the argument is a type that only Rust can write. |
| `crate-traits` | 0 | 25 | A type of Blood with a trait of the crate's own that is `unsafe`, or has types or constants: a key type of one's own (`new_key_type!`), `K: Key`. By hand, a type in the bridge for each, and an alias of each generic type for each of them. Other traits are traits in Blood, with `blood::visible` or `blood::expose`. |
| `closure-in-type` | 0 | 10 | A type that holds a closure which captures, for the time of one call: `NodeFiltered::from_fn(graph, keep)`, and the algorithms that take it by a trait. By hand, with one function for each use. |
| `copy-changed` | 0 | 4 | A `Copy` type of the crate that is not all public data and that Rust lends as `&mut`, to a closure or as a parameter: Bevy's `Transform`. By hand, plain data in its place, copied in and out. |
| `lists-of-objects` | 0 | 4 | Lists of objects next to a value of a type parameter, `Vec<(DefaultKey, V)>`. `Vec<Object>`, `Vec<Object<T>>`, `&[Object]`, `&mut [Object]`, a pair of slices of keys and values, and `Vec<(Occur, Query)>` cross. |
| `object-in-data` | 0 | 4 | A public struct that holds a type with private fields is an object as a whole. Blood reads and changes its public fields by methods, but it is no data: it has no literal, is not compared field by field, and a list of them is one of objects. |
| `collect-borrows` | 0 | 2 | All items of an iterator at once, where they are objects: petgraph's edges, each with its two ends and its weight. By hand, as a list of tuples. A list of borrows, `Vec<&K>` or `Vec<(&K, &V)>`, is one of copies for Blood. |
| `borrowed-or-owned` | 0 | 1 | Whether a `Cow` borrows. By hand, as a question of its own. |
| `impls-for-std` | 0 | 1 | A trait of the crate for a type of std alone: `ExtendFromSlice<T> for Vec<T>`. By hand, as a function. |
| `iterator-parameters` | 0 | 1 | An iterator of Blood's that says how many there are, `size_hint`, and perhaps says it wrong, as an argument. By hand, with a closure that gives the next one and a number. |
| `stand-in-methods` | 0 | 1 | The functions of a type for which another one stands, as `NodeIndex::end()` with `expose(as = Node)`. By hand. |
