# What a `mut` argument lends to be changed does not keep an ordinary list from being read behind a call

**What is wanted.** `pub fn tail(list: &mut [u8]) -> &mut [u8]` from Rust. Rust reads and changes such a list in place, so the result would be a
`Places<u8>` with an address in the list of the caller. That is only right if nobody reads the list while the places live: a slice that somebody
has of it would change under them, and if Rust has that slice as a `&[u8]` at the time, that is undefined behaviour.

**What is wrong.** Where the call stands next to the owner, the checker keeps to that: `live_view: cannot use list while view p borrows it to change it`.
For what came in as a parameter, or is lent by a function in between, it does only if the value leads to a `linear` one (`LoanMeta.alone`, and
`own_path_leads_to_linear` in `compiler/own/flow/alone.blood`). A list of numbers leads to none.

**Smallest example**, without any import. It is accepted, and passes:

```
linear struct Places { priv of: view str, priv pin: std.Linear }
fn Places.release(move this: Places) { let Places { of: _, pin } = move this; std.Linear.consume(move pin) }
fn held(of: [u8]) -> view str from { of } { "" }
fn tail(mut list: [u8]) -> Places from { list } { Places { of: held(list), pin: std.Linear.new() } }
fn outer(mut list: [u8]) -> Places from { list } { tail(mut list) }

fn read_meanwhile(mut list: [u8]) -> u8 {
    let places = outer(mut list)
    let read = list[1]          // should be live_view
    places.release()
    read
}
```

Of 13 such programs 9 were refused as they should be. Accepted were: this one, `outer` with a `mut list: std.Vec<u8>` that passes it on to `tail`, a field
(`fn of_field(mut h: Holder) -> Places from { h } { tail(mut h.list) }`), and an element, the same way.

**What Blood would need.** A way for a signature to say that what it lends may change, whatever the lender is: `from { mut list }`, say, whose loan is
`alone` for all of the place. The functions that the compiler renders for a Rust library would say it, and a function around one would have to, too. That a
`mut` argument which leads to nothing linear can be read meanwhile is on purpose for all others (`docs/features/ownership-spec.md`, and the tests
`lent_alone_tests.blood`), so it cannot just be the rule for every `mut`.

**What was tried.** Nothing in the compiler itself. The programs above were run with the compiler of `blood-fork/` on 2027-01-01. The driver refuses such a function.
