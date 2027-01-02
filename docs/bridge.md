# The bridge: how Blood calls a Rust crate

What the code does now: `driver/`, `cargo-blood/`, and in the fork of Blood `compiler/rustimport/` and `std/rust/`. The
designs of [the bridge](superpowers/specs/2026-12-30-blood-rust-interop-design.md) and of [the import](superpowers/specs/2027-01-01-import-crates-directly-design.md) say why it is so, [add-crate.md](add-crate.md) how a crate is brought over,
[status.md](status.md) what works and what does not. Where the design says something else, this page holds.

`schema_version` of the view is **33** (`RUST_VIEW_SCHEMA` in the fork). It stands for the calling convention as well: another number is refused,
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

- `cargo blood build [-p CRATE] [--target T] [--features F] [--out DIR]` builds **one** crate, with all of its dependencies, into one static library. `DIR` is
  `rust-out` if it is not named. It runs cargo with `blood-rustc` (the driver) as the compiler of that crate. `--features`, `--no-default-features` and
  `--all-features` are those of cargo. The library has one choice of features: a program does not choose them.
- A panic always unwinds, whatever `panic = ".."` of the profile says. Build scripts, procedural macros and `#![no_std]` need nothing special.
  A static library in C comes along; a shared one is named in `package.blood`, too: `ffi: Ffi { linux: Link { libs: ["z"] }, rust: .. }`.
- What a crate registers before `main` is in the program, also of crates that nobody calls: every `#[used]` static with a `link_section`, as `ctor`, `inventory` and `linkme` make them (`driver/src/registered.rs`).
  On wasm32 `_start` runs these functions. In a library for a page, `__wasm_call_ctors` does, which the page calls once, first of all.
- A crate may have its own `#[global_allocator]`, on wasm32 too. There Blood's allocator and that one take pages of the same memory, and neither touches those of the other.
  One that takes memory from `__heap_base` on or with `memory.grow` is fine. A fixed piece of memory that nobody else knows is not.
- On wasm32 a panic ends the machine, as Rust's `std` comes without unwinding there. With the component `rust-src`, `RUSTFLAGS=-Cpanic=unwind CARGO_UNSTABLE_BUILD_STD=std,panic_unwind cargo blood build --target ..`
  builds one that has it. Then a panic drops what it leaves, and is a trap of Blood with exit code 101, as natively. The program needs a machine with exceptions. A page cannot use the instance after it, as after every trap.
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
| `blood::visible` | a struct, an enum, a trait, a free `pub fn`, a `pub const` or a `pub static` of this crate | All public methods come along. One that cannot cross is a **compile error**, unless it has `blood::skip` |
| `blood::expose` | `pub use` of a type, a trait, a function, a constant or a static of another crate, `pub type` | What can cross comes along. The rest is left out **with a note** |
| `blood::skip` | a public method or constant of a `visible` type | Left out on purpose |
| `expose(methods = [a, b])` | as `expose` | Only these. One that cannot cross is a compile error |
| `expose(methods = [.., a])` | as `expose` | All that can cross, and `a` for sure: one that is `#[doc(hidden)]` or `unsafe` is only there if it is named |
| `expose(traits = [A, B])` | as `expose` | Also the methods of these traits. They have to be in scope (`pub use`). One with parameters, as `Index` or `From`, gives a method for each `impl` that fits: see below |
| `expose(with = [layer(L = Retry)])` | as `expose` | The type of a parameter that could be several: `L` is the name of a type parameter or of an argument, `Retry` an exposed type of this module, a primitive, `str` or `String`, also as `&` or `&mut`, or a tuple of such. See below |
| `visible(with = [stage(S = Sieve)])` | as `visible`, not on a trait | The same picks for a method of the type, or for the function itself |
| `visible(data)`, `expose(data)` | as above | The type crosses by value, with every type that it reaches. A part that Blood cannot see into is an error that names the path to it |
| `visible(one_owner)`, `expose(one_owner)` | a `Copy` type with private fields | Blood has one owner of each value, a `release` and `duplicate`, as of any other object. Then a method can lend what goes on reading or changing it, such as `fn iter(&self) -> Iter<'_>` |
| `expose(as = Num)` | `pub use` of a type, `pub type` of one with all its parameters, as `NodeIndex<u32>` | Wherever it crosses, `Num` stands for it. Needs `From<&Theirs> for Num`, and `From<Num> for Theirs` if a function takes one: without that, only results can have it |
| `expose(exact = [u64])` | `pub type` with a type parameter | Real instances for these whole numbers, as fast as in Rust. Each one multiplies the time to build |
| `#![cfg_attr(blood, blood::keeps_any)]` | the crate itself | It keeps values as `dyn Any` and never asks what they are: see "Types apart" in section 6 |
| `#![cfg_attr(blood, blood::tells_types(16))]` | the crate itself | It asks for the `TypeId` of values, or keeps code that makes them, as a reader of serde's for each kind of message: each of the first 16 types of Blood that it gets is a type of its own. From 2 to 200. Each one multiplies the time to build, but only of the functions that can ask: see "Types apart" in section 6 |
| `blood::block_on` | one `fn block_on<F: Future>(f: F) -> F::Output` | How to wait for a future. Without it no `async` function crosses |
| `blood::spawn` | one `fn spawn<F: Future<Output = ()> + Send + 'static>(f: F)` | How to let one run. Gives the `start_` forms |
| `blood::enter` | one `fn enter()` | Runs before every call that is not `async`, and every drop: for a runtime that has to be there. For tokio take the body from `conformance/aio/src/lib.rs`. One that does nothing is an error, one that drops a guard at once a warning; more is not checked |

- **A generic type of this crate** takes the mark `blood::visible` itself, with the bounds that it is defined with: `#[blood::visible] pub struct Queue<T>(Vec<T>)`. A method with a bound of its `impl` alone needs `blood::skip`, or the bound at the type.
- **A generic type of another crate needs a name with its parameters**, `pub type Table<K: Hash + Eq, V> = IndexMap<K, V>;`, and so does each of its iterators, guards and
  entries. The bounds written there are the bounds in Blood. What puts values into a container has to ask for the same as the container (section 6).
- **A type without a size**, as a slice type of the crate, has no values of its own. Name what leads to it: `pub type MapSlice<'a, K, V> = &'a map::Slice<K, V>;`, and `&'a mut` and `Box` of it if the crate
  gives them. Each has the methods that it can have in Rust.
  Or mark the type itself: `#[blood::expose] pub type Slice<K, V> = map::Slice<K, V>;` gives `Slice.Ref`, `Slice.Mut` and `Slice.Box`. The `&` is copied freely and has no `release`. The other two end with one.
- Every exposed type gets these methods from its `impl`s: `next` (`Iterator`), `to_string` (`Display`), `to_debug` (`Debug`), `duplicate` (`Clone`), `clone_from` if the `impl` has one of its own,
  `eq`, `cmp`, `hash`, `default`, `from_str`.
- **A constant or a static is a function without parameters**, with its name in Rust: `rust.MAX()`, `Ipv4Addr.LOCALHOST()`, and so are the constants of a type and those of a trait that the mark names. A list of
  methods names them, too. A constant that is an object is a new one each time. A static is lent for as long as the program runs, `rust.LIMIT().fetch_add(1, .SeqCst)`, or copied if nothing can change it, and a `LazyLock` gives what is in it.
- **Names** are those of Rust, in ASCII: each other letter is its number in Unicode, `grüße` is `gr_fc_df_e`.
- **An `unsafe fn` needs `std.Unsafe`** beside `rust.Rust`: `fn part(x: rust.Row) -> u64 needs { rust.Rust, std.Unsafe } { x.get_unchecked(1) }`. A test or the `main` of the package that links the library opens it,
  `provide { std.Unsafe } { .. }`, and promises there what the function asks for. Of a type of another crate, the mark has to name it. A `static mut` is two such functions, `COUNT()` and `set_COUNT(value)`.
- **A function with `#[target_feature]`** panics if the processor does not have the feature.
- **A trait with parameters** (`traits = [Index, FromIterator, Extend, BitAnd, From]`) is looked up by its `impl`s, those for a borrow of the type included. One `impl`
  keeps the name of the method: `a.bitand(b)`, `IndexSet.from_iter<i32>([1, 2])`, `map.extend([(1, "a")])`. Of several, each says what it is for: `map.index_usize(0)`, `map.index_k(key)`.
  Where there is one for values and one for borrows, Blood gets the one for borrows. All ranges are one: `index_range`.
- **A parameter that can be many types** gets one that serves: a text for `impl AsRef<str>`, `Into<String>` or `Display`, a list for `impl IntoIterator<Item = T>`, and for
  `impl RangeBounds<usize>` two arguments, where it starts and where it ends: `map.drain(.Included(1), .Unbounded)`. `collect` of an iterator gives a list. What is generic over
  another trait (`impl AsContextMut`, `D: Document`) needs its type from the mark: `expose(with = [writer(D = TantivyDocument), get_func(store = &mut Context)])`. For several types list the
  method several times, and each name says for which it is: `layer_retry`, `layer_timeout`. A free function is listed with its own name,
  `expose(with = [count(G = &DiGraph), count(G = &UnGraph)])` on its `pub use`: `count_di_graph` and `count_un_graph`, with the type parameters that the `pub type` of each has. A result
  can borrow from what is picked, as that of `data<'a, T>(store: impl Into<StoreContext<'a, T>>) -> &'a [u8]` with `data(store = &Context)`: it holds the value as any
  other result that borrows does. `&[u8]` picks a slice of numbers or texts, and `_` is what Blood gets without the mark, for when both are wanted:
  `with = [replace(R = _), replace(R = &[u8])]`. What follows from a picked type need not be picked: `select(all = Exprs)` is enough for
  `all: impl IntoIterator<Item = impl Into<SelectExpr>>`. A tuple is picked as Rust writes it, `with = [call(P = (u32, u64), R = ())]`, and is `u32_u64` in the name.
  **Generic code for a type of Rust** is such a pick, too: `expose(with = [never(T = _), never(T = Clock)])` on `pub use` of `never` gives `never<T>()` for values of Blood and `never_clock()`,
  and `to_string(T = Map)` writes an object with the `Serialize` that the crate gives it. Where two picks of a method end with the same type, all of the picked types are in the name: `call_u32_u64_u32`.
- **A trait that a type of std has with the exposed one**, as `impl From<Rope> for String`, gives a function of the exposed type: `traits = [From]` on `Rope` gives `Rope.string_from(rope)`, and `traits = [PartialEq]` gives
  `Rope.str_eq(text, rope)` for `text == rope`. For two types of one struct, as maps with different hashers, the mark says which other one: `with = [eq(other = FastMap)]` gives `a.eq_fast_map(b)`.
- **A method of what the type derefs to** is asked for by name: `methods = [push, first]`, or `with = [get(I = usize)]` beside all that the type has itself. It gets the whole object for the call, and what it lends
  is lent by that. One with `&mut self` needs a `DerefMut`. `deref` itself, which lends the value behind, comes with the trait: `traits = [Deref, DerefMut]`.
- **A lock of std's** is `Mutex<X>` with a name, and so are its guard and the error that holds one: `pub type TillGuard<'a> = MutexGuard<'a, X>;`, `pub type Poisoned<'a> = PoisonError<MutexGuard<'a, X>>;`. The guard has the
  methods of `X` that are listed. It stays on its thread, and its `release` frees the lock. `rust/bridge/src/held/locked.rs` is an example.
- **A method that takes what shares its type** (`fn take(self: Arc<Self>)`, `self: &Arc<Self>`) is one of the `pub type Shared = Arc<X>`, where Blood has the `Arc`: `shared.duplicate().take()`. The same with an `Rc` and a `Box`.
- **A lookup by what is only like a key** (`K: Borrow<Q>`, `Q: Equivalent<K>`) is the pick `like`: `with = [get(Q = _), get(Q = like)]` gives `map.get(key)` and `map.get_like(pair)`. The second takes any value whose type
  has `std.Hash` and `impl std.Equivalent<K>`, which says when it equals a `K`. It stays with Blood, and has the hash of the key if it has the same parts in the same order. A bound has to name the one type of the keys.
- **A closure for a trait of the crate's own** (`impl Replacer`, where the crate has an `impl<F: FnMut(&str) -> String> Replacer for F`) is taken where nothing else fits. Where a text would do as well, the mark says it:
  `with = [replace(R = _), replace(R = FnMut)]` gives `replace` and `replace_fn_mut`. `Fn`, `FnMut` and `FnOnce` all stand for "a closure", and what the `impl` asks for holds.
- **A closure whose parameters are in a marker of its trait** (`impl<F: FnMut(A), A: Param> System<fn(A)> for F`, one for each number of parameters) gets what the mark says of the marker, as Rust writes
  it: `with = [add(M = fn(u32)), add(M = (IsCalled, fn(Gauge, &str) -> bool))]` gives `add_u32` and `add_gauge_str_bool`. A `&` is one for any call. Of a type that borrows, `Gauge<'w>`, the closure gets one for
  the call, if the `impl` has it so: `FnMut(A) + FnMut(A::Item<'_>)`.
- **A closure that may give any type with a trait** (`impl Fn(&str) -> R`, `R: IntoResponse`) gives a text, a list or a value of Blood, the first that fits. Another one is picked as for a parameter:
  `with = [answer(R = _), answer(R = (u16, String))]` gives `answer` and `answer_u16_string`.
- **A closure in the type of the result** (`extract_if<F>(f: F) -> ExtractIf<F>`) needs a name with a box in its place: `pub type Extract<'a, T> = ExtractIf<'a, T, Box<dyn FnMut(&mut T) -> bool + 'a>>;`.
  Rust keeps the closure then, so it comes with a state: `list.extract_if((), { mut _, mut x => x > 3 })`. For an iterator the driver writes that name itself, so the adapters of `Iterator` can be listed:
  `expose(traits = [Iterator], methods = [next, map, zip], with = [map(B = i64), zip(U = Numbers)])` gives `numbers.map(1i64, { mut step, x => step += 1; step })`, a `Numbers.GivenMap`.
- **A method with a parameter that its type has, too** (`fn put<U>` of `Pile<T>`, which the bridge calls `pub type Both<U> = Pile<U>`): the second is `U2` in Blood.
- **An `impl` for more types than one of its own** (`impl<T, const N: usize> From<[T; N]> for Few<T>`, `impl<S2> PartialEq<Set<S2>> for Set<S>`) takes its parameters from the mark as a method does:
  `traits = [From], with = [from(N = 2), from(N = 3)]`.
- **A list of objects** (`Vec<Expr>`, also in a tuple, an `Option`, a `Result`, an error) is a `std.Vec<Expr>` in Blood, and moves with all that is in it: `rust.sum(move exprs)`. A `HashMap` or
  `BTreeMap` with objects for values is a `std.BTreeMap`, a `Box<Expr>` the object itself. Rust gets none of these by `&`, and no object in it may borrow. One with type parameters is a `std.Vec<Entry<T>>`.
- **A slice of objects** (`&[Expr]`, `&mut [Expr]`, `Option<&[Expr]>`) takes a slice of a `std.Vec<Expr>`. Rust gets the bytes of all in one piece for the call, and with `&mut` they go back at its end,
  so no result may borrow from it, and a type with a `Cell` or an atomic in it is refused behind the `&`. What Rust lends is an `Expr.Refs`, with `len`, `get(i)` and `for`, and each element is an `Expr.Ref`.
  As `&mut` it is an `Expr.Muts`: `get(i)` to look at one, `get_mut(i)` and `next()` for an `Expr.Mut`, one at a time, and `release`.
- **A list of objects with a name** is an object itself, which stays in Rust: `#[blood::expose(methods = [new, push, pop, len])] pub type Exprs = Vec<Expr>;`. Each function with a `Vec<Expr>` takes or gives it, and
  Blood fills one with `let list = Exprs.new()` and `list.push(expr)`. Functions of the bridge's own come from a trait, `traits = [..]`.
- **An array of any length** (`const N: usize`) needs its lengths: `with = [get_disjoint_mut(N = 2), get_disjoint_mut(N = 3)]` gives `map.get_disjoint_mut_2(a, b)`. An array of numbers, texts or
  values is one in Blood too, of up to 128 words with values of Blood in it, of up to 8192 texts and the like, and of any number of numbers. One of borrows or objects is an argument for each element, and as a result a tuple of two to twelve, the element itself for one, and `()` for none. An empty array of anything is so, too, except as a part of data, where it is `[T; 0]`.
- **A name that is taken**, by a method of the type or by a trait before it, gets a `_` at its end: `from_slice` of the type and `from_slice_` of the trait.
- **An enum that is an object**, since it borrows or holds objects, has `variant`, which takes it apart: `match map.entry(key).variant() { .Occupied(entry) => .., .Vacant(entry) => .. }`. Blood makes one with `new_<variant>` and
  what the variant holds: `Answer.new_both(token, "x")`. Not if the crate has a `Drop` for it, or the variant is `#[non_exhaustive]` or hidden.
  Each object in it needs a name of its own, `pub type OccupiedEntry<..> = ..;`. The type of the answer is called `Entry.Variant`, and the enum is used up. The other methods of the enum stay.
- **An error with parameters** is an object if it has a name for these, `pub type Overflow<T> = CapacityError<T>;`, and what it says for all others. One that borrows needs a lifetime there: `pub type NoRoom<'a> = CapacityError<&'a str>;`.
- **A trait that holds for some lifetimes only**, as `impl Display for Label<'static>`, is left out, since Blood cannot see which lifetimes a value has. A `pub type Fixed = Label<'static>;` has it, and only what is
  `'static` is a `Fixed`.
- `cargo blood build` prints what it leaves out and why, and the view has the same list under `skipped`.

## 3. How a Rust type looks in Blood

| Rust | Blood |
|---|---|
| numbers, `bool`, `()`, `char`, `Ordering`, `Duration`, `Bound<T>` | the same; `usize` is `u64` on every target |
| `u128`, `i128` | `std.U128`, `std.I128`: two words, which compare, hash and print as the number. For arithmetic `to_bigint()` |
| `!`, as what a function gives | `()`: the call does not come back, but for Blood's compiler the code goes on, and has to give what it owes. A closure of Blood's cannot give it, as nothing keeps it from returning |
| `NonZero<u32>`, `NonZeroU32` and the like | the number, `u32`. Zero traps before Rust is called |
| `*const T`, `*mut T` of a type with a size | its address, a `u64`. Blood cannot read there, and Rust only in an `unsafe fn` |
| `Range<T>`, `RangeInclusive<T>` | a tuple `(start, end)` |
| `PathBuf`, `OsString`, a `Cow` of one, and `&Path`, `&OsStr` also in an `Option` | `std.path.OsPath`, which is any bytes. What is lent is a copy, so no result can borrow from it. An `AsRef<Path>` is a `str`. On wasm32 the bytes have to be UTF-8 |
| `CString`, `&CStr`, `Cow<CStr>` | its bytes, `Vec<u8>`, without the 0 at the end. One inside is a trap |
| `&[IoSlice]` as a parameter | `[Vec<u8>]` |
| `&[Range<usize>]`, `&[Duration]`, `&[u128]`, `&[Option<char>]` as a result: a slice of values that own nothing and have other bytes in Blood, as a struct without `#[repr(C)]` mostly has | `Vec<(u64, u64)>` and so on, a list of copies, which borrows nothing |
| `&Named`, `&Vec<String>`, `&[String]`, `&[Kind]` of an enum, as a result or as what a closure gets | `Named`, `Vec<str>`, `Vec<Kind>`: a copy that is Blood's own, so it costs as much as the data is long |
| `Option<&Named>`, `Option<&[String]>`, `Option<&u64>`, as a parameter | `std.Option<Named>` and so on. What is in it moves: `f(.Some(named.clone()))` if it is needed later |
| `(T,)`, a tuple of one part | `T` |
| `Instant`, `SystemTime` | `std.time.Instant`, `std.time.Timestamp`: the same reading of the same clock. A time that is further away than Blood can say is the nearest that it can |
| `IpAddr`, `Ipv4Addr`, `Ipv6Addr`, `SocketAddr` | `std.sys.IpAddr`, `Ipv4Addr`, `Ipv6Addr`, `SocketAddr`, which has no flow label |
| struct or enum with all fields public | the same struct or enum, by value, also if it contains itself |
| such a struct or enum with a type parameter, `pub type Act<T> = theirs::Act<T>` | a generic one of Blood's, `Act<T>`, by value. It moves as a whole, and ends what it holds. Filled with types of Rust's, as `Act<Node>`, it needs a `pub type` of its own. One with a list of itself does not cross |
| an enum without variants, `enum Nobody {}` | a struct that nobody can make, so `Result<u8, Nobody>` never fails. `Infallible` needs an `expose`, as other types of `std` do |
| `PhantomData<T>`, also as a field | `()` |
| a union | an object, with `U.new_a(1)` and `u.set_b(0.5)` for each public field. To read one is unsafe, so that takes a function of the crate |
| `Vec`, `VecDeque`, `HashMap`, `BTreeMap`, sets, `Box`, `Option`, `Result`, tuples, arrays of such | Blood's own: `Vec`, `Map`, `BTreeMap`, .. |
| the key of a map or a set | a number, a `char`, a text, an `Ordering`, a `BTreeSet`, a `BTreeMap`, or what is made of these. An array is a `Vec` there, as arrays have no order and no hash in Blood: `HashMap<[u8; 2], V>` is `Map<Vec<u8>, V>`, and a key of another length ends the program when it goes to Rust. In a struct that is a key an array is a field of its own, not inside of an `Option` or a tuple. Blood compares all public fields of such a struct, and floats as `==` does: if the crate's `Eq` says otherwise, as for `0.0` and `-0.0`, a map that has two keys on one side and one on the other ends the program |
| `HashMap<K, V, S>` with a hasher that has no `Default` | a `Map` that Rust gives. As a parameter it needs a name, `pub type Counts = HashMap<K, V, S>`, and is an object |
| `Box<str>`, `Box<[T]>` | `str`, `Vec<T>`: a box of a text or of a list only has no room for more |
| `&str`, `String`, `Cow<str>` | `view str` as a result that borrows, else `str` |
| `Arc`, `Rc` of data, `Arc<str>`, `Rc<[T]>` | a copy of what it holds. A struct with a public field of such a type is an object, and the field's method gives the copy. Of an object it needs a name: `pub type Shared = Arc<X>` |
| `&[T]` of numbers or C structs | `[T]` |
| `&[&str]`, `&[(&str, u8)]`, `Vec<&str>`, `HashMap<&str, &[u8]>`, `Option<(&str, u8)>` and the like, as a parameter | `Vec`, `Map`, .. of `str` and `Vec`. Rust borrows from each for the call, or for as long as the operation. A result may borrow from it where it is a copy for Blood, as a `Vec<&str>` is. Anything else that borrows from it or keeps it is refused, and so is `'static` |
| `&'static str`, `&'static [u64]` as a parameter | `str`, `[u64]`: Rust gets a copy that nobody frees, one for each text, however often it comes |
| anything with a private field: an **object** | `T`: `linear`, or used like one. Ends with `x.release()`, once |
| a struct that is an object and has public fields: one that borrows, or has a part with private fields, or is `#[non_exhaustive]` | each public field has a method that reads it, `x.text()` (`x.f0()` for one without a name), `x.set_text(..)`, and `x.part_mut()` where a `&mut` of it can cross. If all its fields are public, `X.new(..)` makes one from them, in their order. If the crate has a method with such a name, that is the one |
| a `Copy` type with private fields | a `Copy` struct that holds its bytes, also with a type parameter, if it holds no value of it and borrows nothing: `Id<T>`. Another with a type parameter is an object, with `duplicate`. A list or a map of such has the bytes of each, and `&[Id]` in a result is a list of copies. A text or a list that one lends of itself, as `ArrayString::as_str` does, is a copy, too; anything else that borrows from one is refused |
| `&T`, `&mut T` of an object, as a result | `T.Ref` (copies, no release), `T.Mut` (has to be released). Of an object with type parameters `T.Ref<K, V>` and `T.Mut<K, V>` |
| `Result<T, E>` | `T`, and the function `fails { E }` |
| `E` that is a struct or enum of data | the same struct or enum. Any other error that can cross, also one with a type parameter, makes the function give a `std.Result<T, E>`, and one that cannot is `E { message: str }`, its `Display` |
| `&Slice`, `&mut Slice`, `Box<Slice>` of a type without a size | what the bridge calls each: the first is copied freely, the others end with `release` |
| `X<'a>` that borrows from an argument | a value that the checker ties to that argument |
| `&mut X<'a>` and a parameter borrowed for `'a`, as in `fn add(&mut self, text: &'a str)` | the argument borrows from that parameter after the call, too, also if the call fails. A `&X<'a>` whose cells can keep it is `mut` |
| an iterator: anything with `next(&mut self) -> Option<X>` | works in `for`, which also ends it |
| `T`, a type parameter | any type of Blood that is `Portable`, `Shareable`, `Storable`, and objects that are `Send + Sync` |
| `&T`, `&[T]` as a result that is what the function was lent, as `fn larger<T: Ord>(a: &T, b: &T) -> &T` | the caller's own value as a `view T`, or a `Rust.Values<T>` of the caller's list, tied to each argument that it could be. No object can borrow from a value or a list of `T` |
| `&mut T`, as a result | `Rust.Place<T>`: `get`, `set`, `replace`, `with({ mut v => .. })`, `release`. Used up by one of the last four |
| `&mut u64`, `&mut String`, `&mut Named`, `&mut Vec<u64>` and other data, as a result | `Rust.U64Place`, `Rust.StringPlace`, `Rust.NamedPlace`, `Rust.VecU64Place`, with the same: an object around the borrow, called after the type of Rust. `get` gives what a `&` of it does, and `with` changes a copy and puts it back. There is no `with` for data of any size but texts and lists of numbers |
| `&mut [T]`, `&mut [u64]`, as a result | `Rust.Places<T>`: `len`, `get(i)`, `set(i, v)`, `next()` for the place of the first that is left, `at(i)` for one place instead of the list, `release`. Of two halves (`split_at_mut`) each is one |
| `&[T]`, as a result | `Rust.Values<T>`, for a `for` |
| `VecDeque<T>`, `HashSet<T>`, `BTreeSet<T>`, `HashMap<K, V>`, `BTreeMap<K, V>`, `Box<[T]>` with values of a type parameter in it | a `Vec` of the values, or of the pairs `(K, V)`, in the order in which Rust has them. What Blood gives becomes the collection, where a later value for the same key takes the place of an earlier one, and the key needs what Rust's collection asks for. Inside of a struct too, and with a `String` for the key. A type that the crate has named for such values, `pub type Queue<T> = VecDeque<T>`, is an object as ever |
| `Box<T>`, `Result<T, E>` as a parameter or inside of something | the value without the box; `std.Result<T, E>` |
| `&Vec<T>` | a slice, as `&[T]` |
| `T: Serialize`, `T: DeserializeOwned` | any type of Blood with `std.Serde` |
| a closure that Rust uses during the call | a closure: `list.retain({ x => x > limit })` |
| a closure that gets a `&mut` of data, as `impl FnMut(&mut Vec<String>)` | the closure's parameter is `mut`: `f({ mut list => list.push("b") })`. It changes a copy, and Rust has that when the closure ends, also if it gives an error. Not if objects are in it |
| a closure that Rust keeps (`'static`, `Send`, `Box<dyn Fn>`), or that is in what the function gives (`f(g: impl Fn(A) -> R) -> impl Fn(A) -> R`, `f<'a>(g: impl Fn(A) + 'a) -> Held<'a>`) | a state and a function that captures nothing: `button.on_click(move seen, { mut seen, x => .. })`. `<name>_with_end` also takes what ends the state |
| a closure that Rust keeps and copies (`Clone`, `Copy`), or has for ever (`&'static`) | the same. All copies have one state, and those of a `FnMut` take turns. Of one that is `Copy` or for ever the state is never ended |
| a function pointer (`fn(A) -> R`, `extern "C" fn`), or a closure with a bound that only a pointer has (`Fn(A) -> R + Debug + Eq`) | a function or a closure that captures nothing, without a state: `table.add({ x => x + 1 })`. A parameter can get 64 different ones while the program runs |
| `Option<impl Fn(A) -> R>`, `Option<&mut dyn FnMut(A)>` | `f(.., g)` with a closure, and `f_without_g(..)` for `None`; for two of them `f_without_g`, `f_without_h` and `f_without_g_h` |
| `&mut u64`, `&mut P` of data, `&mut Vec<String>`, as a parameter, also `&mut self` | `mut` and a variable: `rust.grow(mut named, 3)`. Rust changes a copy, and Blood has it back when the call ends, also one that fails. Not if objects are in it, and not for what `start_f` runs on |
| `&mut T` of an object, as a parameter | `mut` and an object, or a `T.Mut` that Rust has lent: `rust.add_kid(mut kid, "b")` |
| `&mut T` of a type parameter, as a parameter | `mut` and a variable. The value is Rust's for the call and back at its end, also if the call fails or panics |
| `&mut str`, `&mut [char]`, `&mut [Option<u8>]`, `&mut [String]`, as a parameter | `mut` and a `str` or a `Vec`. Rust changes a copy of it, which stays as long as it is |
| `Option<&mut X>` of whatever can be a `&mut X`, as a parameter | `f(mut x)`, and `f_without_x()` for `None`, as with a closure |
| `Option<&T>` of a type parameter, as a parameter | `std.Option<view T>`. If no other argument says what `T` is, the call does: `f<str>(.Some(text))` |
| `&&str`, `&&X`, `&Option<&X>`, as a parameter | what it is without the first `&`, which the wrapper puts back. Not if the result, or something that the function changes, may be for the lifetime of that `&` |
| `&Option<X>` of an object, as a parameter | `std.Option<X.Ref>`: `f(.Some(x.as_ref()))`. Rust looks at a copy of the bytes, so not if a `&` is enough to change them, as in a `Cell`, and not for an `async` function |
| a closure that gets one of Rust's (`impl Fn(&dyn Fn(A) -> R)`) | an object with the method `call`, if the crate has `pub type Next<'a> = Box<dyn Fn(A) -> R + 'a>;`: `chain.layer({ mut next, x => next.call(x) })` |
| a closure that gives a future (`F: Future<Output = R>`, `AsyncFn(A) -> R`, `Pin<Box<dyn Future>>`), or a parameter that is one (`impl Future<Output = R>`, or `F: Future` with `F::Output` in the result, as `tokio::spawn` has it) | a closure that gives the `R`: `app.route("/", { request => .. })`. It runs when Rust calls it, or asks for the value, and the thread waits for it. With tokio, one that calls an `async` function needs a `block_on` with `block_in_place` |
| `Vec<&K>`, `Vec<&str>`, `Vec<&Path>`, `Vec<(&[u8], u32)>` as a result, `collect` of borrows too | a list of copies, `Vec<K>`, which borrows nothing. A `K` of Blood has to be `std.Clone`, and a borrow of an object is none of these |
| `Box<dyn Fn(A) -> R>`, `impl Fn`, `fn(A) -> R`, `impl Iterator`, `Rev<Iter<'a, T>>` as a result | an object with the name that the crate has for the box or the iterator, as a `pub type`. Without one the driver makes it: `Bag.GivenIter` for what `Bag::iter` gives, `Rust.GivenAdder` for the function `adder`; all functions that give the same type share the name of the first. A closure has the method `call`, an iterator `next` |
| `&dyn Shape`, `&mut dyn Shape`, as a parameter, a result, or what a closure or a method of Blood's gets | `Rust.DynShape`, `Rust.MutShape`: objects that borrow what they are made of. Every exposed type with the trait has a way in: `area(rust.Rust.DynShape.from_square(square))`. Of a `MutShape` that is used more than once, a function gets `one.lend_mut()`, or `one.lend()` if it only looks. A `DynShapeStatic`, for `&(dyn Shape + 'static)`, is a `DynShape` by `lend()` |
| `&[&dyn Shape]`, `Vec<&dyn Shape>`, `&mut [&mut dyn Shape]`, `Vec<&mut dyn Shape>` | `Rust.DynShapeList` or `Rust.MutShapeList`, as Blood has no list of borrows: `new()`, `push(..)`, `len()`, `get(i)`, and `get_mut(i)` of a `MutShapeList`. It borrows all that is in it. A closure gets no such slice |
| `Box<dyn Shape>`, `Arc<dyn Shape>`, `Rc<dyn Shape>` | an object with the crate's name for it, a `pub type`, or `Rust.BoxShape`. `from_square(move square)` makes one. A `Stack<T>` has a way in, too, if it asks of its values what the trait does: `pub type Sorted<T: Ord>` |
| the same, of a trait that Blood implements | `Rust.BoxPlugin.new(move state, { state => .. }, { mut state, x => .. })`: a function for each method that the trait does not do itself, those of the traits above it first. None captures anything, as all is in the state. Of one method it is a closure alone. An `io::Error`, or an error made of a `String`, is a text |
| `impl Trait` as a parameter that nothing else fits | the box for it, `Rust.BoxRead`, `Rust.BoxIterator<T>`: an iterator of Blood's that is asked one by one is `Rust.BoxIteratorU32.new(move 0u32, { mut n => n += 1; .Some(n) })`. Where a list would do, `impl IntoIterator`, the mark picks a box that has a name, `with = [fill(I = _), fill(I = Asked)]`, for `bag.fill_asked(..)` |
| `async fn fetch` | `fetch(..)` waits. `start_fetch(..)` gives an operation: `wait`, `cancel`, `is_finished`, `wait_timeout`, `wait_cancel`, `pending` for `Rust.Pending.wait_any`. What its result borrows from, and what an argument borrows, stays as it is until the operation has ended and the result is gone. Any other `&mut` is given to the operation, `start_read(move file)`, and comes back in front of the result. A value behind a `&T` is given to it too, `start_find(move key)`, and ends there. A closure that the call lends is given to the operation with a state, as one that Rust keeps: `start_each(move 0u64, { mut n, line => n += line.len() })`. Then, or if something in the future is not `Send`, the operation stays on its thread, and goes on while that waits for anything of the crate or asks for the state of an operation |
| `fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<R>` | a function that waits and gives the `R`, as an `async` one: `poll_next()`, `start_poll_next()`. Nobody gives a `Context`. Rust asks it until it is ready, so what it takes is a borrow or `Copy`, and the result borrows from no `&mut` |
| `Pin<&mut T>`, `Pin<&T>`, `Pin<Box<T>>`, also as `self` | `mut` and the object, the object, the object by value. A `T` that is not `Unpin` has to stay in its box: with `#[blood::expose] pub type PinnedCoil = Pin<Box<Coil>>;` the methods that pin their `Coil` are methods of `PinnedCoil` |

**Names.** What Blood adds is always inside of something, where the crate cannot have a type: what belongs to a type is inside of it (`Entry.Variant`, `Tree.Ref`, `Tree.Mut`, `Tree.Any`, `Client.StartedFetch`, `Bag.GivenIter`, `Rust.DynShape`),
the rest inside of the service (`Rust.Place`, `Rust.Values`, `Rust.Pending`, `Rust.StartedNap` of a free function). So a crate may use every name for its own types, except `Rust`.

A method or function called `copy` or `clone`, and a method `release` of an object, get a `_` at the end, as Blood has taken these names: `file.copy_(to)`.

Operators and traits of Blood do not apply to objects: it is `a.eq(b)`, `a.to_string()`, `a.duplicate()`. The message for `a == b` says so.

Bounds of a type parameter: `Clone` is `std.Duplicate`, `Eq` `std.Eq`, `Ord` and `PartialOrd` `std.Ord` (code that asks for `PartialOrd` alone sees that a NaN is in no order), `Hash` `std.Hash`, `Debug` and `Display` both `std.Show`, `Default` `std.Default`, `Copy`
`std.Copy`, serde's `std.Serde`. A value may be one that has to be ended: `std.Ends`, which objects have and `@derive(std.Ends)` gives. Every type that is `Clone` in Blood has both `std.Ends` and `std.Duplicate`.
Of the others, an object has `std.Duplicate` if the crate's type is `Clone` and has no parameters, and a type of your own by `@derive(std.Ends, std.Duplicate)`. By hand it is `std.Duplicate.duplicate`, and `std.Ends.copied`, which gives `.Some` of
that: a container that Rust copies asks the latter, since it took the value without knowing whether it has copies, and traps where there is none.

### Where each kind can stand

`y` works, `copy` too, where Blood gets a copy of what Rust lends, and `-` is refused by the driver with a reason. "Given" is what a closure of Blood's gets, "answer" what it gives back. Made with a generated crate of 71 kinds in 17
positions on 2027-01-01: 660 of the 1,207 cells work as far as `blood check` says, 547 are refused. These columns stand for all 17: `Option` and `Ok` of a result and an `async` result
take what a result takes, an `async` function what a function takes, a closure that Rust keeps what a lent one does.

| Kind | parameter | `Option` of it | in a tuple parameter | result | in a tuple result | `Vec` of it, result | given | answer |
|---|---|---|---|---|---|---|---|---|
| number, `char`, `Duration`, `u128`, `Instant`, `SystemTime`, `IpAddr` and the like, `NonZero`, raw pointer, `Range`, `RangeInclusive`, plain struct or enum, tuple, array | y | y | y | y | y | y | y | y |
| `String`, `Vec<number>`, `Vec<String>`, `HashMap`, `PathBuf`, `OsString`, `CString`, data | y | y | y | y | y | y | y | y |
| `Cow<str>`, `Cow<Path>`, `Cow<OsStr>`, `Cow<CStr>` | y | y | y | y | y | y | y | y |
| `&str`, `&[number]`, `&[plain]` | y | y | parts | y | y | copy | y | lent |
| `&plain` | y | y | parts | y | y | copy | y | - |
| `&data`, `&[String]`, `&[Kind]` of an enum | y | y | parts | copy | copy | - | copy | - |
| `&[&str]`, `&[(&str, u8)]`, `&[&[number]]` | y | y | parts | - | - | - | - | - |
| `Vec<&str>` | y | y | - | copy | copy | - | - | - |
| `HashMap<&str, number>`, sets and the like | y | y | - | - | - | - | - | - |
| `&Path`, `&OsStr`, `&CStr` | y | y | parts | copy | copy | copy | y | - |
| `&mut plain` | y | y | parts | y | y | - | y | - |
| `&mut data`, `&mut Vec<String>` | y | y | parts | y | y | - | y | - |
| `&mut [number]`, `&mut [plain]` | y | y | parts | y | y | - | y | - |
| `&mut String`, `&mut Vec<number>` | y | y | parts | y | y | - | y | - |
| `&mut str`, `&mut [char]`, `&mut [(u8, u8)]`, `&mut [String]` | y | y | parts | - | - | - | - | - |
| object, generic object | y | y | parts | y | y | - | y | y |
| `Copy` object | y | y | y | y | y | y | y | y |
| `&[Copy object]` | y | - | parts | copy | - | - | copy | - |
| `&mut Copy object` | y | y | parts | y | y | - | y | - |
| `&Object` | y | y | parts | y | y | - | y | lent |
| `&mut Object` | y | y | parts | y | - | - | y | - |
| object that borrows, `X<'a>` | y | y | parts | y | y | - | y | lent |
| `T`, `Vec<T>` | y | y | y | y | y | y | y | y |
| `(T, u32)`, `(T, String)`, `[T; 2]`, `Bound<T>` | y | y | y | y | y | y | y | y |
| `Vec<(K, V)>`, `Vec<Vec<T>>`, `Vec<(String, T)>`, `Vec<(T, Vec<String>)>` | y | y | y | y | y | y | y | y |
| `VecDeque<T>`, `HashSet<T>`, `HashMap<K, V>`, `BTreeMap<String, V>`, `Box<T>`, `Result<T, String>` | y | y | y | y | y | y | y | y |
| `&T` | y | y | parts | y | y | copy | y | - |
| `&mut T` | y | y | parts | y | y | - | y | - |
| `&[T]` | y | y | parts | y | y | copy | y | - |
| `&mut [T]` | y | y | parts | y | y | - | y | - |
| `&Vec<T>` | y | - | parts | y | y | - | y | - |
| `&mut Vec<T>` | y | - | parts | - | - | - | - | - |
| `S` with serde alone | y | y | y | y | y | y | - | - |
| `Vec<S>` | y | y | y | y | y | y | - | - |
| `Arc<data>`, `Rc<data>` | y | y | y | y | y | y | y | y |
| `Vec<Object>`, `Vec<Object<T>>`, `HashMap<K, Object>`, `(Object, String)`, `Box<Object>` | y | y | y | y | y | y | y | y |
| `&[Object]` | y | y | parts | y | y | - | y | - |
| `&mut [Object]` | y | y | parts | y | y | - | y | - |
| `&Vec<(T, u32)>`, `Arc<Object>` | - | - | - | - | - | - | - | - |

`parts`: each part of the tuple is an argument, `cut(text, 2)` for `fn cut(x: (&str, usize))`, as with an array of these. So Blood sees what the result borrows, or what Rust keeps. Inside of an `Option` such a tuple is a copy of its texts and lists, and refused if it has objects or values of a type parameter.

`lent`: a borrow that a closure gives is a part of what it gets, `rust.each(bag, { item => item.name() })`, and the closure captures nothing: Rust may keep the answer for
longer than the closure is there. For a `'static` borrow it gives a constant, and may capture. A closure that Rust keeps can lend if it is a `FnOnce`.

A `&[&str]` is a list of texts in Blood (`frame.select_columns(["a", "b"])`), made for the call, so nothing that the function gives back or keeps may borrow from it.

The error of a `Result` can be whatever its value can be, a borrow as well: a guard, a part of an argument. A struct or an enum with a name is what the Blood function `fails` with. For any other error, as the number of `binary_search`, a `T`, a tuple or an object, it gives a
`std.Result<T, E>`. An error that cannot cross, as one of another crate, crosses as its text, or as its name if it has none. An error with `std::error::Error` has the method `causes`:
the texts of what caused it, the nearest first.

`e2e/kinds` tests kinds inside tuples, arrays and options in 21 places; `just kinds` makes more of them. What it refuses is listed with reasons in
`target/e2e/<compiler>/kinds/refused.tsv`.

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
- **`&mut String`, `&mut str`, `&mut Vec<number>`:** the value goes in as a copy and comes back through `a<i>_out`, three words.
- **`&mut` of other data:** the same, with its words in `a<i>_out`, or the six words of a stream. Rust writes them after the result, as that can be a copy of what it borrows from the argument.
- **`&mut T` of a type parameter:** the address of the value's 8 words. Rust takes the value from there and puts it back at the end, a panic included.

**Data of any size** (texts in structs, lists of structs, maps, trees) is a stream: `u64` words and one buffer for all texts, written and read once from front to back. The
table is at the top of `driver/src/parcel.rs`. A result is six words (address and length of both buffers, and both capacities). With capacities of 0 the buffers belong to the thread
and hold until its next result; else Blood gives the six words back to `0release`. All streamed arguments of a call share one stream after the other arguments. For types
that contain themselves both sides look at the stack before each level.

**Type parameters** (`driver/src/erased.rs`, `driver/src/kinds/element/`). Rust has one instance for all types of Blood: `Any<N, P>`, the value's own words (`N` is 1, 3 or 8; what is
larger is in a box of Blood's) and the address of a function of Blood that knows the type, the **glue**. `Bits<N, P>` is the same for `T: Copy`.

- In front of the other parameters come `sizes`, one byte for each type parameter, and the glue of each parameter that an argument is made of.
- The word for a `&T` in a result is its address, or has the highest bit if it is a value of an argument: then the 23 bits behind say which argument, and the lower 40 which value of a list. Rust has only had a copy of it.
- A value crosses as 8 words. `&T` in a result is its address.
- The glue is `(operation, a, b, null) -> u64`. Operations: 0 end, 1 clone, 2 equal, 3 compare, 4 hash, 5 end of a hash, 6 to 9 lists (fill, empty, give, end), 10 show, 11 end of
  show, 12 default, 16 write, 17 describe, 18 end of those, 19 read, 20 id of the type, 22 end of a text that a trait of the crate
  has given, from 64 on the functions of such traits.
- An operation that the function which put the value in did not ask for traps with `std.rust.not_asked`.
- An `exact` number has a "size" of its own above 8, and real instances behind it.
- With `tells_types`, a parameter that is `'static` and not `Copy`, and what has values in common with it, is `Any<8, 1000 + n>`, where `n` is the number of the type. The library gives one
  to each type of Blood when it first comes (`apart` in the view), and the byte in `sizes` is that number. A function with more than 1100 instances is left out with a note.

**A trait of Rust's own** (`T: BorshSerialize`) is one that values of Blood have if the bridge says how, in terms of what Blood has:

```rust
#[cfg(blood)]
impl<const N: usize, const P: usize> BorshSerialize for crate::__blood_any::Any<N, P>
where
    Self: serde::Serialize,
{ .. }
```

`Any` stands for every value of Blood; where the bounds say `T: Copy`, it is `Bits` and needs the `impl` as well. A function with `T: BorshSerialize` then takes each type with `std.Serde`. What the code uses has to be in the
`where`. The type has no other use in the crate, and inside it is called `Self`: it is one type for all of Blood's, so a `static` of it would mix them. `conformance/formats/src/borsh_values.rs` is an example.
Traits of `std` with arguments (`Add<T>`, `Sum<T>`, `PartialOrd<u8>`) and those for other texts (`LowerHex`) come the same way from a trait that the types of Blood implement: `rust/bridge/src/generics/traits_of_std.rs`.

**A trait that types of Blood implement** has a mark: `#[blood::visible]` on a trait of the crate, `#[blood::expose]` on the `pub use` of another crate's. It is a trait in Blood as well, with a function for each that has no body in Rust:

```rust
#[blood::visible] pub trait Card: Ord { fn rank(&self) -> u32; fn title(&self, lang: &str) -> String; }
```
```blood
impl rust.Card for Playing { fn rank(this: Self) -> u32 { this.value }  fn title(this: Self, lang: view str) -> str { .. } }
```

Each function with `C: Card` takes a type that has it, and what stands above it (`Ord`) is a bound in Blood, too. The functions of all these traits have numbers in the glue from 64 on. `a` is the address of a block of words: the status and the word of a closure's
`Reply`, then the arguments as a closure gets them. A text that is given stays in the block until operation 22 ends it. What a closure needs a helper for is moved with one here, too. The function itself has no `needs`, so it
cannot call the library: it can keep an object, and no method of it is there. A borrow in the result is a part of the parameters with its lifetime: the trait says `from { this }`, and the checker holds each `impl` to it. See `driver/src/kinds/own_trait/`.
A function without a value, `fn first() -> Self` or `fn name() -> String`, is asked with the glue that the running call has brought for the type, as `T::default()` is: what has such a bound says `"made": true` in the view.
A value of another type parameter that the trait gives and has not taken, `trait Stage<O> { fn run(&mut self) -> O; }`, goes the same way.
**A type or a constant in a trait** (`type Out; const MOST: usize;`) is not for Blood. The bridge writes the trait once more, with a parameter in place of the type, and a wrapper that has the crate's trait:
`struct ByParameter<S, O>(S, PhantomData<fn() -> O>)` with `impl<S: StageWith<O>, O> Stage for ByParameter<S, O> { type Out = O; const MOST: usize = 3; .. }`. A `pub type Belt<S: StageWith<O>, O> = theirs::Belt<ByParameter<S, O>>` works, too. See `rust/bridge/src/generics/associated.rs`.
A trait with type parameters, `trait Weigher<K, V>`, is asked for with other type parameters of the same function or type (`W: Weigher<K, V>`), at most two: the glue of the value is made for all three. In the view the need is `trait Weigher<K, V>`. One `impl` for a type of Blood, as Blood has no more.

**Serde alone** as the bounds of a parameter that stands by itself (`T`, `&T`, `&[T]`, `Option<T>`) takes a faster way: words, texts and a description of the type (`driver/src/kinds/serde/`, `std/serde.blood`).
If the function needs any other bound, or has `T` inside of something (`Vec<Option<T>>`, `(T, u8)`, a container), serde goes through the glue.

**Closures** (top of `driver/src/kinds/closure/mod.rs`): a C function and its context. Each word of an argument is a parameter of the C function. Its `Reply` has other numbers: 0 no answer because Blood
unwinds, 1 done or `Ok`, 2 `Err`, 3 the answer is in Rust's room, `1 + n` variant `n`. A closure that Rust keeps comes with its state, 16 words that Rust owns and ends once. For a function pointer
(`"pointer": true`) that state is `()`. An `Option` of a closure (`"optional": true`) has one more word, whether there is one.

**Operations** (top of `driver/src/kinds/operation/mod.rs`): `0start_..` gives the operation, `0wait_..` its result and ends it, `0wait_for` asks with a time limit, `0cancel` drops the future where it waits. `first`, `listen` and
`leave` are behind `Rust.Pending.wait_any`. Each operation ends exactly once. One whose future is not `Send` is polled by its own thread, in each of these calls (`local.rs`).

## 5. The view

`view.bview.json`, written by `driver/src/view.rs`, read by `compiler/rustimport/`. A bridge has one. An import has one for each crate, with the same `lib_digest`, and no `sources`: those are in `state.json` (below).

| Field | |
|---|---|
| `schema_version`, `crate`, `rustc`, `target`, `lib_digest` | the digest is BLAKE3 of the library |
| `sources` | local files with their digests, relative to the view. No crates of the registry: `Cargo.lock` is in the list |
| `types` | `struct`, `enum` (with `stream`, `recursive`, `key` if so), `object` (`size`, `align` if it is more than a word, `drop`, `send`, `sync`, `lifetimes`, `elements`), `inline` (`Copy` with private fields), `message` (an error as its text) |
| `functions` | `owner`, `name`, `symbol`, `params`, `result`, `error`, `borrows`; and if there is a reason `keeps`, `lent_symbol`, `generics`, `elements`, `async` |
| a `result` of the kind `parts` | `name` and `variants` with their `fields`: the type that only this function gives, for an enum of objects |
| `skipped` | `item`, `reason`, and `instead` if the item is there under another path |
| `helpers`, `exact`, `apart`, `traits`, `stream`, `operations`, `values` | only if a function needs them |
| `module` of a free function, `crate` of a named type | in an import: the module that it is in, and the other crate that has the type |
| `unnamed` of a type | the driver has made up the name, as `Bag.GivenIter`, for what has none in Rust |

- `borrows` has a list for each lifetime in the result: `{"param": i}` is the borrow of that parameter, `{"param": i, "lifetime": n}` one that its type passes on. An empty list is `'static`.
- `keeps` has one `{"param": i, "lifetime": n, "from": [..]}` for each lifetime of an argument into which the call may put what others borrow. `from` is a list as in `borrows`.
- `async` is `{"start": null}` or has the type of the operation, its symbols, and which parameters are `lent` to it, or borrow themselves, and which are `taken` and come back. Its result may borrow from the ones that are lent.
- `elements` are type parameters with what they `need`, and `made` if Rust makes values of it or asks its type something without one: then the call passes the glue; `generics` those that only serde reads or writes.
- A size holds for one target. Nothing else in the view tells of a layout.

Beside the library of an import lies `state.json`, written by `cargo-blood/src/import.rs` and read by `compiler/drive_core/workspace/manifest/crates.blood`, with a `schema_version` of its own (1):
digests of the request, of `Cargo.lock`, of the tools and of each local source file, `BLOOD_CPU`, `RUSTFLAGS`, and the version of each crate. By it `blood` tells without starting anything of Rust
whether the import is current. An editor does not compare the two variables.

## 6. Safety

What a crate's author and a Blood program can rely on: safe Blood code causes no undefined behaviour through an import of safe Rust. What the bridge cannot make safe, it refuses.

- **Borrows.** What borrows in Rust is a view in Blood, tied to what it borrows from. Changing, moving or ending that while the view lives is refused. What comes out of a `&mut` keeps the object from
  being read, too. Refused in the driver: a result that borrows from a temporary copy, and an argument that
  has to live for `'static` and is no text and no slice of numbers. What a call can put
  into an argument, that argument borrows from then on. Refused if the place may be shared (`Rc<RefCell<..>>`, `&Cell<..>`, a pointer), as Blood would know about one of its owners only.
- **Ends.** An object ends once, on every way out. `defer x.release()` is the usual form.
- **Threads.** `Send` and `Sync` come from rustc. An object without them cannot reach another task.
- **Values that no type names.** A box or an iterator can have values of Blood in it of which its type says nothing. That is safe since every type parameter is
  `std.Portable + std.Shareable + std.Storable` in Blood: no value in Rust borrows, or has to stay on its thread.
- **Panics.** A panic in Rust is caught and is a trap in Blood. On wasm32 it ends the machine. A stack that is used up ends the program with Blood's report, on a thread that Rust has started without one. A trap of Blood inside a closure that Rust calls ends the program.
- **Types apart.** All types of Blood are one type to Rust. So the driver looks through the finished library and refuses it if something asks for the `TypeId` of a type with a value of Blood in it
  (`told_apart.rs`), or keeps code that can make such a value (`makers.rs`). One such function stops the build of a bridge's whole library. An import leaves out the functions that lead
  there, with the reason, and builds again, until the library holds; if it cannot tell which one it is, everything that could be. A library that fails the check is never published.
  A `Box<dyn Any>` with such a value is refused for the `type_id` in its table of functions, even if nobody calls it. With the mark `keeps_any` that place gets a
  function that panics, so the library is built, and a question that comes at run time is a trap, never a wrong answer. Code that names the type when it asks is refused as before.
  With the mark `tells_types(16)` a crate may ask (`driver/src/kinds/apart/`). Equal numbers are equal types, for as long as the process runs, and no type of Blood is one of Rust's: `TypeId::of::<T>()` is
  not that of `u64` if `T` is Blood's `u64`. The type that is one too many is a trap. Such a crate may keep code that makes a value, too (`Box<dyn Fn(&str) -> T>` with `T: DeserializeOwned + 'static`): the number says the type, at any time and on any thread. A value made so has all operations that any function has asked of its type by then (`kinds/apart/runtime.rs`). What is `Copy` is still one type, so asking for that is refused, and so is every question about a
  parameter that is not `'static`. An operation that the function which put the value in did not ask for is a trap here too.
- **Same bounds for what leads into a container.** A value has only the operations of the function that put it in. So where a result is tied to another type of the call, as `Entry<K, V>` is to
  `IndexMap<K, V: PartialEq>`, and a value can get in through it, it has to ask for the same bounds, or the function is refused. An iterator takes no values and may ask for less (`driver/src/subset/leads.rs`).
- **Not covered:** `unsafe` inside the crate, what a caller with `std.Unsafe` promises, stack overflow inside Rust (ends the program without a word), and what a C program does with a Blood library.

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
- A function in generated Blood that takes `mut this` and changes what is in Rust has to write to a field of `this`, if only what is there already. The checker goes by what the function does: without a write, what was read
  before the call stays valid for it.
- A name of a local in generated Blood comes from `fresh`.
- If the two sides no longer understand each other, raise `schema_version` in `driver/src/view.rs` and `RUST_VIEW_SCHEMA` in the fork
  (`compiler/drive_core/workspace/manifest/rust.blood`).
