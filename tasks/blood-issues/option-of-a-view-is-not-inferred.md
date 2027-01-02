# The type parameter in `std.Option<view T>` is not found from `.Some(x)`

**What is wanted.** `pub fn first_or<T>(x: Option<&T>)` from Rust is `fn first_or<T>(x: std.Option<view T>)` in Blood, and `first_or(.Some(text))`
says what `T` is as well as `f(text)` does for a `view T`.

**What is wrong.** The value in `.Some(..)` gets its own type first, and that is not compared with `view T` while `T` is open.

**Smallest example**, without any import:

```
fn shown<T>(x: std.Option<view T>) -> bool { x is .Some(_) }
fn same<T>(x: T, y: std.Option<view T>) -> bool { let _ = x; y is .Some(_) }

test "text" { let t = "a"; assert shown(.Some(t)) }                 // type_mismatch: expected `std.Option<view ?0>`, found `std.Option<str>`
test "known" { let t: Vec<str> = ["a"]; assert same(t, .Some(t)) }  // passes
test "named" { let t = "a"; assert shown<str>(.Some(t)) }           // passes
```

A number and a list in the place of the text are refused like it.

**What Blood would need.** Where a variant is made for an expected type with an open parameter behind a `view`, the payload's type has to be unified with what is
behind the `view`, as an argument's is.

**What was tried.** Nothing in the compiler. The programs above were run with the compiler of `blood-fork/` on 2027-01-02. The bridge works as it is: the type is named at
the call where no other argument has it.
