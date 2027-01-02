# An array of values that have to be consumed cannot be taken apart

`[T; N]` may hold values that are not `Discard`, such as a `linear` struct, and nothing gets them out again:

```blood
linear struct Ticket { number: u64 }
fn Ticket.close(move t: Ticket) { let Ticket { number: _ } = move t }

test "three tickets" {
    let all: [Ticket; 3] = [Ticket { number: 1 }, Ticket { number: 2 }, Ticket { number: 3 }]
    for one in move all { one.close() }
}
```

- `for one in move all` is refused: `linear value must be consumed before scope exit`, and `borrowed view` for `move one`, since
  a loop over an array lends its elements. For a `Vec` the same loop takes them.
- `let [a, b, c] = move all` is a syntax error: there are no slice patterns.
- A function for it cannot be written: nothing is generic over the length of an array, so there is no `fn to_vec<T>(move a: [T; N])`
  and no impl of a trait for arrays of any length, either.

Expected: `for one in move all` takes the elements of an array as it does those of a `Vec`, also where one is not `Discard`, and a
`break` or `return` in between is refused as it is there.
