# A borrow that two values share

**What is missing.** Two values can lead to the same place in memory, and a function that gets one of them may put a borrow into that place. Then
the other one borrows from the same owner, and nothing in its type or in the signature of the function says so. The checker ties a
value to its owners one value at a time (`compiler/own/`), and has no name for "what these two borrow".

**Smallest example**, as a library of Rust that Blood imports:

```rust
#[derive(Clone)]
pub struct Pins<'a>(Rc<RefCell<Vec<&'a str>>>);
impl<'a> Pins<'a> {
    pub fn pin(&self, text: &'a str) { self.0.borrow_mut().push(text) }
    pub fn first(&self) -> Option<&'a str> { self.0.borrow().first().copied() }
}
```

```
let pins = rust.Pins.new()
let other = pins.duplicate()
{
    let text = "a".clone()
    pins.pin(text)        // `pins` can be tied to `text` here, `other` can not
    pins.release()
}
other.first()             // would read what is freed
```

**What was tried.** The import ties the argument that is changed to the new owner behind the call (`Call.keep` in `compiler/rustimport/borrow.blood`).
That is right where the object has the place for itself, and the driver accepts only those (`has_alone` in `driver/src/borrows.rs`).

**What Blood would need.** A region that several values name: `duplicate` gives a value of the same region, `pin` adds an owner to the region, and
the checker keeps every value of a region from outliving any of its owners.
