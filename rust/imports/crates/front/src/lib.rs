//! The smallest case of each rule by which a crate is imported as it is. Nothing here knows of Blood, but for one line that
//! a crate may have: see `exact_name`.

pub mod left_out;
pub mod map;
pub mod paths;
pub mod set;

use std::hash::Hash;
use std::num::NonZeroUsize;

// Each item has one path in Blood, the shortest. What is re-exported belongs to this crate, a whole crate too, as long as
// the crate that defines it is not in the list.
pub use back;
pub use back::Thing;
pub use paths::deep::Short;

/// At the top, with an item of each kind. `paths` has others with the same names.
pub struct Top(u32);

impl Top {
    pub fn new(x: u32) -> Top {
        Top(x)
    }

    pub fn get(&self) -> u32 {
        self.0
    }
}

pub enum Kind {
    Empty,
    Number(u32),
}

pub fn free(x: Kind) -> u32 {
    match x {
        Kind::Empty => 0,
        Kind::Number(x) => x,
    }
}

/// An item that the build may not leave out.
#[cfg_attr(blood, blood::visible)]
pub fn exact_name() -> String {
    "front".into()
}

// The type asks for nothing, `insert` for keys that can be found, and `sort` for more than that.

pub struct Map<K, V>(Vec<(K, V)>);

pub struct Iter<'a, K, V>(std::slice::Iter<'a, (K, V)>);

impl<K, V> Map<K, V> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Map(Vec::new())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<K: Hash + Eq, V> Map<K, V> {
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        match self.0.iter_mut().find(|entry| entry.0 == key) {
            Some(entry) => Some(std::mem::replace(&mut entry.1, value)),
            None => {
                self.0.push((key, value));
                None
            }
        }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.0.iter().find(|entry| entry.0 == *key).map(|entry| &entry.1)
    }

    pub fn sort(&mut self)
    where
        K: Ord,
    {
        self.0.sort_by(|a, b| a.0.cmp(&b.0));
    }

    /// What Blood makes of it is called `Place` inside of `Rust`, so the type `Place` of this crate is not in its way.
    pub fn first_mut(&mut self) -> Option<&mut V> {
        self.0.first_mut().map(|(_, value)| value)
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter(self.0.iter())
    }
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|entry| (&entry.0, &entry.1))
    }
}

/// Only `get` asks for `Copy`, so a cell of texts is there without it.
pub struct Cell<T>(T);

impl<T> Cell<T> {
    pub fn new(x: T) -> Self {
        Cell(x)
    }

    pub fn swap(&mut self, x: T) -> T {
        std::mem::replace(&mut self.0, x)
    }

    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T: Copy> Cell<T> {
    pub fn get(&self) -> T {
        self.0
    }
}

// No type of Blood is a pixel. The crate has a name for one form.

pub trait Pixel {
    const SIZE: usize;
}

pub struct RgbPixel;

impl Pixel for RgbPixel {
    const SIZE: usize = 3;
}

pub struct Image<P: Pixel> {
    width: usize,
    pixels: std::marker::PhantomData<P>,
}

impl<P: Pixel> Image<P> {
    pub fn new(width: usize) -> Self {
        Image { width, pixels: std::marker::PhantomData }
    }

    pub fn bytes(&self) -> usize {
        self.width * P::SIZE
    }
}

pub type Rgb = Image<RgbPixel>;

/// It needs a type of the standard library that has a name.
pub fn room(x: NonZeroUsize) -> usize {
    x.get()
}

// Objects of another crate, as they are.

pub fn take(thing: Thing) -> u32 {
    thing.id()
}

pub fn look(thing: &Thing) -> u32 {
    thing.id() * 2
}

pub fn lend(mut thing: Thing, f: impl FnOnce(&mut Thing)) -> Thing {
    f(&mut thing);
    thing
}

/// The type is in `back` alone: without `back` in the list it is `front.back.Watch`.
pub fn watched(watch: &back::Watch) -> usize {
    watch.ended()
}

/// Nothing here re-exports the type, so its crate has to be in the list for it.
pub fn marked(mark: &side::Mark) -> u8 {
    mark.0
}

/// A list that owns what is in it.
pub struct Shelf<T>(Vec<T>);

impl<T> Shelf<T> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Shelf(Vec::new())
    }

    pub fn put(&mut self, x: T) {
        self.0.push(x);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.0.pop()
    }

    pub fn first(&self) -> Option<&T> {
        self.0.first()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// A type with the name of what Blood has for a `&mut V`: see [`Map::first_mut`].
pub struct Place(u32);

impl Place {
    pub fn new(number: u32) -> Place {
        Place(number)
    }

    pub fn number(&self) -> u32 {
        self.0
    }
}
