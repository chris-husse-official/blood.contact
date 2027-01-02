# A map whose hasher has no `Default` cannot be taken from Blood

**What is wanted.**

```rust
pub struct Seeded(u64);
impl BuildHasher for Seeded { .. }

#[blood::visible]
pub fn count(all: HashMap<String, u32, Seeded>) -> usize { all.len() }
```

**What happens.** `count` is refused: its map crosses to Blood only. As a result, inside of one, and as an argument of a closure such a map is a
`Map` in Blood, and the hasher stays behind.

**Why.** Blood sends the entries, and the wrapper makes the map of them. For that it needs a hasher, and nothing in the crate says how to make one.

**What was looked at.**
- Blood could give the hasher as well, as an argument of its own. Inside of a struct, a list or what a closure gives there is no place for one.
- The crate can name the map, `#[blood::expose] pub type Counts = HashMap<String, u32, Seeded>`. It is an object then, which a function of the
  crate makes, and crosses in every position. That works today.

**What would solve it:** a mark that names a function, as in `#[blood::expose(made_by = Seeded::new)] pub use Seeded`. The wrapper would call that in the
place of `Default::default()`: `Hashes::made` in `driver/src/kinds/data/runtime.rs` is the only place that makes one.
