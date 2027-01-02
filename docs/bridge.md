# The bridge: how Blood calls a Rust crate

What the code does now: `driver/`, `cargo-blood/`, and in the fork of Blood `compiler/rustimport/` and `std/rust/`. The
designs of [the bridge](superpowers/specs/2026-12-30-blood-rust-interop-design.md) and of [the import](superpowers/specs/2027-01-01-import-crates-directly-design.md) say why it is so, [add-crate.md](add-crate.md) how a crate is brought over,
[status.md](status.md) what works and what does not. Where the design says something else, this page holds.

`schema_version` of the view is **10** (`RUST_VIEW_SCHEMA` in the fork). It stands for the calling convention as well: another number is refused,
and after a change of either side every library has to be built again: an import by the next command, a bridge with `cargo blood build`.

## 1. From a crate to a Blood package

There are two ways. A user **imports** crates: `package.blood` names them, and there is no Rust to write. A **bridge** by hand, with marks, is what we use ourselves: for the crates at the
root of this repository, in `conformance/`, and for the tests of the bridge.

### The import

```
crates in package.blood -- blood: cargo-blood import --> .blood/rust/<target>/current/ (one library, a view of each crate) -- blood --> program
```

- `ffi: Ffi { rust: Rust { crates: [Crate { name: "jiff", version: "0.2" }] } }`. A `Crate` has `name`, and `version` or `path`; it can have `as`, `features`, `default_features`, `require`
  (paths that the import may not leave out) and `exact`. Beside `crates`, `Rust` can have `profile: Profile { lto, opt_level, codegen_units }`, and neither `dir` nor `targets`.
- The crates of all packages of a project are one request: one library, one `Cargo.lock` beside `package.lock`, no crate in two versions. A package sees only the crates that it names.
- `blood build`, `check`, `test` and `run` bring the import up to date first. If nothing that it was made from has changed, no tool of Rust is started. `--offline` (or `BLOOD_OFFLINE`)
  keeps cargo off the network, `--frozen` also off `Cargo.lock`, and a command that writes nothing refuses an import that is not current.
- Cargo runs once for all crates, always with `--release`, on a crate that `cargo-blood` generates in Blood's build folder, never in the project's folder. `cargo-blood` is the one beside
  `blood`, or in the folder that `BLOOD_RUST_TOOLS` names. The toolchain is found through `rustup` and is never installed: the message prints the command.
- Each crate is a namespace with one service, `Rust`, and a namespace in it for each module of Rust. An item has one path, the shortest public one.
- What is public and reachable is imported, without what is `#[doc(hidden)]` or begins with `__`. What cannot cross is left out with its reason and stops nothing, unless `require` names it.
- `blood rust` lists the crates of the project, `blood rust <crate>` what of one is left out. A crate imported by `path` can require an item itself, with `blood::visible`.

### A bridge by hand

```
bridge crate (Rust, with marks) -- cargo blood build --> rust-out/libblood_rust.a + rust-out/view.bview.json -- blood --> program
```

- `cargo blood build [-p CRATE] [--target T] [--out DIR]` builds **one** crate, with all of its dependencies, into one static library. `DIR` is
  `rust-out` if it is not named. It runs cargo with `blood-rustc` (the driver) as the compiler of that crate.
- A Blood package with a bridge has one library: `ffi: Ffi { rust: Rust { dir: "rust-out" } }`. For wasm it lists a directory for each target:
  `targets: [RustTarget { target: "wasm32-wasi", dir: "rust-wasi" }]`. The directory has to be inside the package.
- Only the package that is built can import a library. A dependency with one is refused.
- The name of the crate (`[lib] name`) is the namespace in Blood, and its service is `Rust`: `needs { rx.Rust }`, `provide { rx.Rust }`.
- Blood makes its source from the view in memory. Nothing is generated on disk.
- Blood refuses the library if it does not fit the view, is for another target, or if a local source file listed in the view has changed or is not
  where the view says. The message says to run `cargo blood build` again. So a `rust-out/` cannot be copied elsewhere.
- Environment variables are not in the view. `BLOOD_CPU` says for which CPU both the crate and the program are compiled (`x86-64-v3` if it is not set);
  `RUSTFLAGS` win over it. Use the same value for both: nothing compares them.

## 2. The marks

They are for a bridge by hand. An import needs none.

Write them as `#[cfg_attr(blood, ..)]`, so the crate stays plain Rust, and tell cargo about the name:
`[lints.rust] unexpected_cfgs = { level = "warn", check-cfg = ["cfg(blood)"] }`.

| Mark | On | Meaning |
|---|---|---|
| `blood::visible` | a struct, an enum, a free `pub fn` of this crate | All public methods come along. One that cannot cross is a **compile error**, unless it has `blood::skip` |
| `blood::expose` | `pub use` of a type or function of another crate, `pub type` | What can cross comes along. The rest is left out **with a note** |
| `blood::skip` | a public method of a `visible` type | Left out on purpose |
| `expose(methods = [a, b])` | as `expose` | Only these. One that cannot cross is a compile error |
| `expose(traits = [A, B])` | as `expose` | Also the methods of these traits. They have to be in scope (`pub use`). One with parameters, as `Index` or `From`, gives a method for each `impl` that fits: see below |
| `expose(with = [layer(L = Retry)])` | as `expose` | The type of a parameter that could be several: `L` is the name of a type parameter or of an argument, `Retry` an exposed type of this module, a primitive, `str` or `String`, also as `&` or `&mut`. See below |
| `visible(data)`, `expose(data)` | as above | The type crosses by value, with every type that it reaches. A part that Blood cannot see into is an error that names the path to it |
| `expose(as = Num)` | `pub use` of a type, `pub type` of one with all its parameters, as `NodeIndex<u32>` | Wherever it crosses, `Num` stands for it. Needs `From<&Theirs> for Num`, and `From<Num> for Theirs` if a function takes one: without that, only results can have it |
| `expose(exact = [u64])` | `pub type` with a type parameter | Real instances for these whole numbers, as fast as in Rust. Each one multiplies the time to build |
| `#![cfg_attr(blood, blood::keeps_any)]` | the crate itself | It keeps values as `dyn Any` and never asks what they are: see "Types apart" in section 6 |
| `blood::block_on` | one `fn block_on<F: Future>(f: F) -> F::Output` | How to wait for a future. Without it no `async` function crosses |
| `blood::spawn` | one `fn spawn<F: Future<Output = ()> + Send + 'static>(f: F)` | How to let one run. Gives the `start_` forms |
| `blood::enter` | one `fn enter()` | Runs before every call that is not `async`, and every drop: for a runtime that has to be there. For tokio take the body from `conformance/aio/src/lib.rs`. One that does nothing is an error, one that drops a guard at once a warning; more is not checked |

- **A generic type needs a name with its parameters**, `pub type Table<K: Hash + Eq, V> = IndexMap<K, V>;`, and so does each of its iterators, guards and
  entries. The bounds written there are the bounds in Blood. What puts values into a container has to ask for the same as the container (section 6).
- **A type without a size**, as a slice type of the crate, has no values of its own. Name what leads to it: `pub type MapSlice<'a, K, V> = &'a map::Slice<K, V>;`, and `&'a mut` and `Box` of it if the crate
  gives them. Each has the methods that it can have in Rust. The `&` is copied freely and has no `release`. The other two end with one.
- Every exposed type gets these methods from its `impl`s: `next` (`Iterator`), `to_string` (`Display`), `duplicate` (`Clone`), `eq`, `cmp`, `hash`, `default`,
  `from_str`.
- **A trait with parameters** (`traits = [Index, FromIterator, Extend, BitAnd, From]`) is looked up by its `impl`s, those for a borrow of the type included. One `impl`
  keeps the name of the method: `a.bitand(b)`, `IndexSet.from_iter<i32>([1, 2])`, `map.extend([(1, "a")])`. Of several, each says what it is for: `map.index_usize(0)`, `map.index_k(key)`.
  Where there is one for values and one for borrows, Blood gets the one for borrows. All ranges are one: `index_range`.
- **A parameter that can be many types** gets one that serves: a text for `impl AsRef<str>`, `Into<String>` or `Display`, a list for `impl IntoIterator<Item = T>`, and for
  `impl RangeBounds<usize>` two arguments, where it starts and where it ends: `map.drain(.Included(1), .Unbounded)`. `collect` of an iterator gives a list. What is generic over
  another trait (`impl AsContextMut`, `D: Document`) needs its type from the mark: `expose(with = [writer(D = TantivyDocument), get_func(store = &mut Context)])`. For several types list the
  method several times, and each name says for which it is: `layer_retry`, `layer_timeout`. A free function is listed with its own name,
  `expose(with = [count(G = &DiGraph), count(G = &UnGraph)])` on its `pub use`: `count_di_graph` and `count_un_graph`, with the type parameters that the `pub type` of each has. What the method makes of a
  picked borrow cannot be its result. `&[u8]` picks a slice of numbers or texts, and `_` is what Blood gets without the mark, for when both are wanted:
  `with = [replace(R = _), replace(R = &[u8])]`. What follows from a picked type need not be picked: `select(all = Exprs)` is enough for
  `all: impl IntoIterator<Item = impl Into<SelectExpr>>`. What neither does, as a tuple for a parameter, needs a free function by hand.
- **A list of objects** is an object itself, once it has a name: `#[blood::expose(methods = [new, push, pop, len])] pub type Exprs = Vec<Expr>;`. Each function with a `Vec<Expr>` takes or gives it, and
  Blood fills one with `let list = Exprs.new()` and `list.push(expr)`. Functions of the bridge's own come from a trait, `traits = [..]`. A slice of objects (`&[Expr]`) does not cross yet.
- **An array of any length** (`const N: usize`) needs its lengths: `with = [get_disjoint_mut(N = 2), get_disjoint_mut(N = 3)]` gives `map.get_disjoint_mut_2(a, b)`. An array of numbers, texts or
  values is one in Blood too, of up to 128 words. One of borrows or objects is an argument for each element, and as a result a tuple of two to four, the element itself for one, and `()` for none.
- **A name that is taken**, by a method of the type or by a trait before it, gets a `_` at its end: `from_slice` of the type and `from_slice_` of the trait.
- **An enum that is an object**, since it borrows or holds objects, has `variant`, which takes it apart: `match map.entry(key).variant() { .Occupied(entry) => .., .Vacant(entry) => .. }`.
  Each object in it needs a name of its own, `pub type OccupiedEntry<..> = ..;`. The type of the answer is called `Entry.Variant`, and the enum is used up. The other methods of the enum stay.
- **An error with parameters** is an object if it has a name for these, `pub type Overflow<T> = CapacityError<T>;`, and what it says for all others. An error that borrows has no such name.
- `cargo blood build` prints what it leaves out and why, and the view has the same list under `skipped`.

## 3. How a Rust type looks in Blood

| Rust | Blood |
|---|---|
| numbers, `bool`, `()`, `char`, `Ordering`, `Duration` | the same; `usize` is `u64` on every target. Not `u128`, `i128` |
| struct or enum with all fields public | the same struct or enum, by value, also if it contains itself |
| `Vec`, `VecDeque`, `HashMap`, `BTreeMap`, sets, `Box`, `Option`, `Result`, tuples, arrays of such | Blood's own: `Vec`, `Map`, `BTreeMap`, .. |
| `&str`, `String`, `Cow<str>` | `view str` as a result that borrows, else `str` |
| `&[T]` of numbers or C structs | `[T]` |
| anything with a private field: an **object** | `T`: `linear`, or used like one. Ends with `x.release()`, once |
| a `Copy` type with private fields | a `Copy` struct that holds its bytes |
| `&T`, `&mut T` of an object, as a result | `T.Ref` (copies, no release), `T.Mut` (has to be released) |
| `Result<T, E>` | `T`, and the function `fails { E }` |
| `E` that is a struct or enum of data | the same struct or enum. Any other error that can cross makes the function give a `std.Result<T, E>`, and one that cannot is `E { message: str }`, its `Display` |
| `&Slice`, `&mut Slice`, `Box<Slice>` of a type without a size | what the bridge calls each: the first is copied freely, the others end with `release` |
| `X<'a>` that borrows from an argument | a value that the checker ties to that argument |
| an iterator: anything with `next(&mut self) -> Option<X>` | works in `for`, which also ends it |
| `T`, a type parameter | any type of Blood that is `Portable`, `Shareable`, `Storable`, and objects that are `Send + Sync` |
| `&mut T`, as a result | `Rust.Place<T>`: `get`, `set`, `replace`, `with({ mut v => .. })`, `release`. Used up by one of the last four |
| `&mut [T]`, `&mut [u64]`, as a result | `Rust.Places<T>`: `len`, `get(i)`, `set(i, v)`, `next()` for the place of the first that is left, `at(i)` for one place instead of the list, `release`. Of two halves (`split_at_mut`) each is one |
| `&[T]`, as a result | `Rust.Values<T>`, for a `for` |
| `T: Serialize`, `T: DeserializeOwned` | any type of Blood with `std.Serde` |
| a closure that Rust uses during the call | a closure: `list.retain({ x => x > limit })` |
| a closure that Rust keeps (`'static`, `Send`, `Box<dyn Fn>`) | a state and a function that captures nothing: `button.on_click(move seen, { mut seen, x => .. })`. `<name>_with_end` also takes what ends the state |
| `Box<dyn Fn(A) -> R>`, `impl Fn`, `impl Iterator` as a result | an object, if the crate has a `pub type` for the box; a closure has the method `call` |
| `async fn fetch` | `fetch(..)` waits. `start_fetch(..)` gives an operation: `wait`, `cancel`, `is_finished`, `wait_timeout`, `wait_cancel`, `pending` for `Rust.Pending.wait_any` |

**Names.** What Blood adds is always inside of something, where the crate cannot have a type: what belongs to a type is inside of it (`Entry.Variant`, `Tree.Ref`, `Tree.Mut`, `Tree.Any`, `Client.StartedFetch`),
the rest inside of the service (`Rust.Place`, `Rust.Values`, `Rust.Pending`, `Rust.StartedNap` of a free function). So a crate may use every name for its own types, except `Rust`.

A method or function called `copy` or `clone`, and a method `release` of an object, get a `_` at the end, as Blood has taken these names: `file.copy_(to)`.

Operators and traits of Blood do not apply to objects: it is `a.eq(b)`, `a.to_string()`, `a.duplicate()`. The message for `a == b` says so.

Bounds of a type parameter: `Clone` is `std.Clone`, `Eq` `std.Eq`, `Ord` and `PartialOrd` `std.Ord` (code that asks for `PartialOrd` alone sees that a NaN is in no order), `Hash` `std.Hash`, `Debug` and `Display` both `std.Show`, `Default` `std.Default`, `Copy`
`std.Copy`, serde's `std.Serde`. Without `Clone`, a value may be one that has to be ended: `std.Ends`, which objects have and `@derive(std.Ends)` gives.

### Where each kind can stand

`y` works, `-` is refused by the driver with a reason. "Given" is what a closure of Blood's gets, "answer" what it gives back. Made with a generated crate of 71 kinds in 17
positions on 2027-01-01: 660 of the 1,207 cells work as far as `blood check` says, 547 are refused. These columns stand for all 17: `Option` and `Ok` of a result and an `async` result
take what a result takes, an `async` function what a function takes, a closure that Rust keeps what a lent one does.

| Kind | parameter | `Option` of it | in a tuple parameter | result | in a tuple result | `Vec` of it, result | given | answer |
|---|---|---|---|---|---|---|---|---|
| number, `char`, `Duration`, plain struct or enum, tuple, array | y | y | y | y | y | y | y | y |
| `String`, `Vec<number>`, `Vec<String>`, `HashMap`, data | y | y | y | y | y | y | y | y |
| `Cow<str>` | y | y | y | y | y | y | y | - |
| `&str`, `&[number]`, `&[plain]`, `&plain` | y | y | - | y | y | - | y | - |
| `&data`, `&[String]`, `&[&str]` | y | - | - | - | - | - | - | - |
| `&mut plain` | - | - | - | - | - | - | y | - |
| `&mut [number]`, `&mut [plain]` | y | - | - | y | y | - | - | - |
| `&mut String`, `&mut Vec<number>` | y | - | - | - | - | - | - | - |
| object, `Copy` object, generic object | y | y | - | y | y | - | y | y |
| `&Object` | y | y | - | y | y | - | y | - |
| `&mut Object` | y | - | - | y | - | - | y | - |
| object that borrows, `X<'a>` | y | y | - | y | y | - | y | - |
| `T`, `Vec<T>` | y | y | y | y | y | y | y | y |
| `(T, u32)`, `(T, String)`, `[T; 2]`, `Bound<T>` | y | y | y | y | y | y | y | y |
| `Vec<(K, V)>`, `Vec<Vec<T>>`, `Vec<(String, T)>` | y | y | y | y | y | y | y | y |
| `&T` | y | - | - | y | y | - | y | - |
| `&mut T` | - | - | - | y | y | - | y | - |
| `&[T]` | y | y | - | y | y | - | y | - |
| `&mut [T]` | y | - | - | y | y | - | - | - |
| `&mut Vec<T>` | y | - | - | - | - | - | - | - |
| `S` with serde alone | y | y | - | y | y | y | - | - |
| `Vec<S>` | y | - | - | y | y | - | - | - |
| `Vec<Object>` without a name, `&Vec<(T, u32)>`, `&[Object]`, `Box<Object>`, `Arc<Object>`, `Vec<&str>`, `u128`, `&Path`, `Range`, `NonZero` without a name | - | - | - | - | - | - | - | - |

A `&[&str]` is a list of texts in Blood (`frame.select_columns(["a", "b"])`), made for the call, so nothing that the function gives back or keeps may borrow from it.

The error of a `Result` can be whatever its value can be, if it owns all it has. A struct or an enum with a name is what the Blood function `fails` with. For any other error, as the number of `binary_search`, a `T`, a tuple or an object, it gives a
`std.Result<T, E>`. An error that cannot cross, as one of another crate, crosses as its text.

`e2e/kinds` tests kinds inside tuples, arrays and options in 21 places; `just kinds` makes more of them. What it refuses is listed with reasons in
`target/e2e/kinds/refused.tsv`.

## 4. The call

One `extern "C"` function for each exposed function, and one for each object type that drops it. The same on every target.

```
__blood_<crate>__<Owner>__<name>([sizes], [glue..], [out: *mut u64], <slots>, <arguments>) -> Reply { status: u64, word: u64 }
__blood_<crate>__<Type>__drop([sizes], object: *mut T) -> Reply
```

| `status` | |
|---|---|
| 0 | the result; its first word is `word` |
| 1 | the error of a `Result`; its first word is `word` |
| 2 | Rust panicked, or a number did not fit `usize`. Blood traps |

- **Words.** Rust writes a result as `u64` words and Blood reads them. Blood never looks at Rust's layout. A scalar is one word, a struct its fields in order, an
  enum or `Option` its number and then room for the largest variant, a text or list address and length, an owned one also the capacity.
- **`out`** is there only if the result or the error has more than one word. Word `k >= 1` is at `out[k]`; `out[0]` is not written.
- **Slots:** one for each object in the result, in the order of the type. Rust writes the object there, and only if the result has it.
- **Arguments.** Plain data: its words, each a `u64` parameter if there are at most four (`REGISTER_WORDS`, a constant in both `driver/src/wrappers.rs` and
  `compiler/rustimport/call.blood`), else one pointer to them. Texts and lists: address and length. Objects: the address of their storage; by value they are moved out, whatever
  the status is. `Copy` objects of up to four words: their bytes as `u64`s. An `Option` of a text, list or object: a `bool` in front.
- **Owned buffers** in a result are blocks of `malloc` that belong to Blood from then on.
- **`&mut String`, `&mut Vec<number>`:** the value goes in as a copy and comes back through `a<i>_out`, three words.

**Data of any size** (texts in structs, lists of structs, maps, trees) is a stream: `u64` words and one buffer for all texts, written and read once from front to back. The
table is at the top of `driver/src/parcel.rs`. A result is six words (address and length of both buffers, and both capacities). With capacities of 0 the buffers belong to the thread
and hold until its next result; else Blood gives the six words back to `0release`. All streamed arguments of a call share one stream after the other arguments. For types
that contain themselves both sides look at the stack before each level.

**Type parameters** (`driver/src/erased.rs`, `driver/src/kinds/element/`). Rust has one instance for all types of Blood: `Any<N, P>`, the value's own words (`N` is 1, 3 or 8; what is
larger is in a box of Blood's) and the address of a function of Blood that knows the type, the **glue**. `Bits<N, P>` is the same for `T: Copy`.

- In front of the other parameters come `sizes`, one byte for each type parameter, and the glue of each parameter that an argument is made of.
- A value crosses as 8 words. `&T` in a result is its address.
- The glue is `(operation, a, b, null) -> u64`. Operations: 0 end, 1 clone, 2 equal, 3 compare, 4 hash, 5 end of a hash, 6 to 9 lists (fill, empty, give, end), 10 show, 11 end of
  show, 12 default, 16 write, 17 describe, 18 end of those, 19 read, 20 id of the type.
- An operation that the function which put the value in did not ask for traps with `std.rust.not_asked`.
- An `exact` number has a "size" of its own above 8, and real instances behind it.

**Serde alone** as the bounds of a parameter takes a faster way: words, texts and a description of the type (`driver/src/kinds/serde/`, `std/serde.blood`). If the function
also needs `Eq`, `Ord`, `Hash` or a container of `T`, serde goes through the glue.

**Closures** (top of `driver/src/kinds/closure/mod.rs`): a C function and its context. Each word of an argument is a parameter of the C function. Its `Reply` has other numbers: 0 no answer because Blood
unwinds, 1 done or `Ok`, 2 `Err`, 3 the answer is in Rust's room, `1 + n` variant `n`. A closure that Rust keeps comes with its state, 16 words that Rust owns and ends once.

**Operations** (top of `driver/src/kinds/operation/mod.rs`): `0start_..` gives the operation, `0wait_..` its result and ends it, `0wait_for` asks with a time limit, `0cancel` drops the future where it waits. `first`, `listen` and
`leave` are behind `Rust.Pending.wait_any`. Each operation ends exactly once.

## 5. The view

`view.bview.json`, written by `driver/src/view.rs`, read by `compiler/rustimport/`. A bridge has one. An import has one for each crate, with the same `lib_digest`, and no `sources`: those are in `state.json` (below).

| Field | |
|---|---|
| `schema_version`, `crate`, `rustc`, `target`, `lib_digest` | the digest is BLAKE3 of the library |
| `sources` | local files with their digests, relative to the view. No crates of the registry: `Cargo.lock` is in the list |
| `types` | `struct`, `enum` (with `stream`, `recursive`, `key` if so), `object` (`size`, `align` if it is more than a word, `drop`, `send`, `sync`, `lifetimes`, `elements`), `inline` (`Copy` with private fields), `message` (an error as its text) |
| `functions` | `owner`, `name`, `symbol`, `params`, `result`, `error`, `borrows`; and if there is a reason `lent_symbol`, `generics`, `elements`, `async` |
| a `result` of the kind `parts` | `name` and `variants` with their `fields`: the type that only this function gives, for an enum of objects |
| `skipped` | `item`, `reason`, and `instead` if the item is there under another path |
| `helpers`, `exact`, `stream`, `operations`, `values` | only if a function needs them |
| `module` of a free function, `crate` of a named type | in an import: the module that it is in, and the other crate that has the type |

- `borrows` has a list for each lifetime in the result: `{"param": i}` is the borrow of that parameter, `{"param": i, "lifetime": n}` one that its type passes on. An empty list is `'static`.
- `async` is `{"start": null}` or has the type of the operation, its symbols, and which parameters are `lent` to it and which are `taken` and come back.
- `elements` are type parameters with what they `need`; `generics` those that only serde reads or writes.
- A size holds for one target. Nothing else in the view tells of a layout.

Beside the library of an import lies `state.json`, written by `cargo-blood/src/import.rs` and read by `compiler/drive_core/workspace/manifest/crates.blood`, with a `schema_version` of its own (1):
digests of the request, of `Cargo.lock`, of the tools and of each local source file, `BLOOD_CPU`, `RUSTFLAGS`, and the version of each crate. By it `blood` tells without starting anything of Rust
whether the import is current. An editor does not compare the two variables.

## 6. Safety

What a crate's author and a Blood program can rely on: safe Blood code causes no undefined behaviour through an import of safe Rust. What the bridge cannot make safe, it refuses.

- **Borrows.** What borrows in Rust is a view in Blood, tied to what it borrows from. Changing, moving or ending that while the view lives is refused. What comes out of a `&mut` keeps the object from
  being read, too. Refused in the driver: a result that borrows from a temporary copy, from nothing, or through a lifetime that links two parameters in a way that Blood cannot follow.
- **Ends.** An object ends once, on every way out. `defer x.release()` is the usual form.
- **Threads.** `Send` and `Sync` come from rustc. An object without them cannot reach another task.
- **Panics.** A panic in Rust is caught and is a trap in Blood. On wasm32 it ends the machine. A trap of Blood inside a closure that Rust calls ends the program.
- **Types apart.** All types of Blood are one type to Rust. So the driver looks through the finished library and refuses it if something asks for the `TypeId` of a type with a value of Blood in it
  (`told_apart.rs`), or keeps code that can make such a value (`makers.rs`). One such function stops the build of a bridge's whole library. An import leaves out the functions that lead
  there, with the reason, and builds again, until the library holds; if it cannot tell which one it is, everything that could be. A library that fails the check is never published.
  A `Box<dyn Any>` with such a value is refused for the `type_id` in its table of functions, even if nobody calls it. With the mark `keeps_any` that place gets a
  function that panics, so the library is built, and a question that comes at run time is a trap, never a wrong answer. Code that names the type when it asks is refused as before.
- **Same bounds for what leads into a container.** A value has only the operations of the function that put it in. So where a result is tied to another type of the call, as `Entry<K, V>` is to
  `IndexMap<K, V: PartialEq>`, and a value can get in through it, it has to ask for the same bounds, or the function is refused. An iterator takes no values and may ask for less (`driver/src/subset/leads.rs`).
- **Not covered:** `unsafe` inside the crate, stack overflow inside Rust (ends the program without a word), and what a C program does with a Blood library.

## 7. Changing the bridge

**Each kind of value has a module of its own, on both sides, with nearly the same names:** `driver/src/kinds/<kind>/` and `compiler/rustimport/<kind>.blood`.

| File of `driver/src/kinds/<kind>/` | |
|---|---|
| `mod.rs` | what the kind is |
| `take.rs` | which types are of this kind, where they may stand, and why not elsewhere |
| `make.rs` | its code in the wrappers, and its part of the view (`view.rs` if that is long) |
| `runtime.rs` | what is pasted into the crate for it |

- What is asked of every kind is one `match` with a call for each: in the driver `subset/positions.rs`, `encode.rs`, `wrappers.rs`, `view.rs`, in Blood `kinds.blood` and `words.blood`. Don't give one an
  arm for "all others": without it a new kind doesn't compile until every question has an answer. Nothing else about a kind belongs there.
- `subset/recognise.rs` decides which kind a type is. It goes by rustc's types, so there no compiler reminds you of a new kind. The order of its arms is a rule: a type is of the first kind that takes it.
- What is about no single kind has its own module as well: borrows (`borrows.rs`, `borrow.blood`), the calling convention (`encode/fields.rs`, `call.blood`), streams (`parcel.rs`, `stream.blood`), bounds
  (`erased/`, `glue.blood`), which function crosses (`subset/`).
- The fork is compiled by the released Blood 0.0.28, which is stricter than the fork's own compiler: a method of a `priv` type is not found by `x.method()` in another file. So a type whose methods are spread over
  the files of the kinds (`Call`, `Crate`, `Streaming`) has no `priv`. `~/.blood/bin/blood check compiler/rustimport` in `blood-fork/` tells in a minute; `just check` tells too.
- **To move code without changing it:** `python3 tools/same.py record` before, then `python3 tools/same.py driver` and `python3 tools/same.py blood` after each step. They compare every wrapper, view and refusal,
  and all rendered Blood, byte for byte. Never record again in between.

- Everything new, and every bug, has its smallest case in `rust/`, the crate that the gates run: [add-crate.md](add-crate.md#the-crate-rust). What has to be refused goes into `rust/refused/`.
- A new kind of value: try it in every column of the table above, inside a closure, and in an `async` function. Add it to `LEAVES` or `BORROWS` in `e2e/kinds/generate.py`, and run `just kinds`.
- No name of a crate or of a test in the driver, the compiler or `std`.
- What an import takes from a crate is decided in `driver/src/reader.rs` (what is public, and its path) and `driver/src/import.rs` (what is left out, until the library holds). A reason that gives advice goes through
  `driver/src/reasons.rs`: whoever imports a crate can't change it, so the import has a text of its own there.
- A new need of a type parameter: a row in `TRAITS` of `driver/src/erased/bounds.rs`, an arm in `blood_trait` (`compiler/rustimport/element.blood`) and in `glue_source` (`glue.blood`).
- A new wrapper through which Rust can make a `T` has to call `expect` (`erased.rs`), or the library is refused.
- What Rust gets as an address has to live to the end of the call: `std.rust.hold`.
- A name of a local in generated Blood comes from `fresh`.
- If the two sides no longer understand each other, raise `schema_version` in `driver/src/view.rs` and `RUST_VIEW_SCHEMA` in the fork
  (`compiler/drive_core/workspace/manifest/rust.blood`).
