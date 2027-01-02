# An object of Rust's that borrows from values of Blood: `fn iter<T>(x: &[T]) -> Iter<'_, T>`

This one is for the bridge, and not for Blood. It is a draft here because it has not been posted anywhere.

**What works.** A function that gives back a `&T`, a `&[T]`, or an `Option`, a `Result` or a tuple of these, from a `&T` or a `&[T]` that it was lent. The
wrapper compares addresses and says which value it is, and Blood lends its own (`driver/src/kinds/element/back.rs`).

**What does not.** An object that holds such a borrow:

```rust
pub struct Steps<'a, T>(std::slice::Iter<'a, T>);
#[blood::expose] pub type AnySteps<'a, T> = Steps<'a, T>;
#[blood::visible] pub fn steps<T>(all: &[T]) -> Steps<'_, T> { Steps(all.iter()) }
```

Refused: "its result borrows from `all`, whose values Rust only has during the call: return which one it is, or take a `Vec`".

**Why.** In Rust, each value of a type parameter has the address of the function that knows it in front, and is as large as one of three sizes. So Rust sees
copies of the bits in a list of the wrapper's, and that ends with the call. The object would keep addresses in it, and nobody can tell the wrapper
where in the object they are.

**What was tried.** Only the function above, with the driver of 2027-01-01: to accept it would be a use after free.

**What it would take.** The copies have to live as long as the object: the wrapper gives the list to Blood as a second thing to hold, and Blood ends it after
the object, without ending the values. For that an object with such a lifetime needs a field for it, and a function that hands the borrow on to a second
object has to hand on the list as well. For a list of numbers (`&[u64]`) none of this is needed: these are read in place.

**Until then.** A function that takes a `Vec<T>` and gives an object that owns it, or one that gives positions.
