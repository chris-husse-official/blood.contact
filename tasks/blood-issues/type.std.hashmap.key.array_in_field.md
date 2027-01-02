# An array has `std.Eq`, but neither `std.Ord` nor `std.Hash`

`[T; N]` equals another through the `impl std.Eq for [T]` of slices: the compiler falls back to it. It does not for the other two, though
slices have all three:

```
fn same<T: std.Hash + std.Ord>(a: T, b: T) -> bool { std.Ord.cmp(a, b) is .Equal && std.Hash.hash(a) == std.Hash.hash(b) }

test "arrays as keys" {
    assert same<[u8; 2]>([1, 2], [1, 2])
    let map: std.Map<[u8; 2], u32> = std.Map.new()
}
```

- Both lines are refused: `no impl of std.Hash for [u8; 2]`.
- `@derive(std.Ord, std.Hash)` takes a field `[u8; 2]`, as the derive goes through the elements itself. It refuses `Option<[u8; 2]>`,
  `(u8, [u8; 2])` and `std.Box<[u8; 2]>`: `its type has no Hash impl`.
- Nobody can write the missing impls, since nothing is generic over the length of an array.

**What it means for a Rust library.** `HashMap<[u8; 2], V>` is a `std.Map<std.Vec<u8>, V>` in Blood, whose keys are checked to have two elements
when they go to Rust. A struct that is a key and has an array inside of an `Option`, a tuple or a box in a field cannot cross as one.

**What Blood would need.** The fallback from `[T; N]` to the impl of `[T]` for `std.Ord` and `std.Hash` too. For `std.Eq` it is in `impl_match`
(`traits_tests.blood`, "impl_match falls back from [T; N] to [T] only for std.Eq and keeps explicit array impls") and in the lowering
(`cfg/array_eq.blood`).

**What was tried.** The derives above, each with a value, with the compiler of `blood-fork/` on 2027-01-02: fields that are arrays of numbers,
texts, options, structs and arrays work. Nothing was changed in the compiler for this.
