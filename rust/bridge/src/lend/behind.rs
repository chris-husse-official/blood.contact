//! Types with methods of what they deref to: of the standard library, and of the crate itself.

pub use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub struct Beads<T>(Vec<T>);

impl<T> Beads<T> {
    pub fn new() -> Self {
        Beads(Vec::new())
    }
    /// Not the one of the list.
    pub fn is_empty(&self) -> bool {
        false
    }
}

impl<T> Deref for Beads<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> DerefMut for Beads<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

/// `push`, `pop` and `len` are of the `Vec`, the others of the slice behind that.
#[cfg_attr(blood, blood::expose(
    methods = [new, is_empty, push, pop, len, first, last_mut, iter, contains, swap, split_at], with = [get(I = usize)]
))]
pub type BeadRow<T: PartialEq> = Beads<T>;

/// What a clasp holds. It borrows its name.
#[cfg_attr(blood, blood::visible)]
pub struct Pendant<'n> {
    name: &'n str,
    turns: u32,
}

impl<'n> Pendant<'n> {
    pub fn name(&self) -> &'n str {
        self.name
    }
    pub fn turns(&self) -> &u32 {
        &self.turns
    }
    pub fn turn(&mut self, by: u32) -> u32 {
        self.turns += by;
        self.turns
    }
    pub fn rename(&mut self, name: &'n str) {
        self.name = name;
    }
}

/// Lends what is in it, and panics if that is nothing.
pub struct Clasp<P>(Option<P>);

impl<P> Deref for Clasp<P> {
    type Target = P;
    fn deref(&self) -> &P {
        self.0.as_ref().expect("the clasp is empty")
    }
}

impl<P> DerefMut for Clasp<P> {
    fn deref_mut(&mut self) -> &mut P {
        self.0.as_mut().expect("the clasp is empty")
    }
}

impl<'n> Clasp<Pendant<'n>> {
    pub fn of(name: &'n str) -> Self {
        Clasp(Some(Pendant { name, turns: 0 }))
    }
}

#[cfg_attr(blood, blood::expose(methods = [of, name, turns, turn, rename]))]
pub type NecklaceClasp<'n> = Clasp<Pendant<'n>>;

/// Has methods for whoever shares it.
#[cfg_attr(blood, blood::visible)]
pub struct Ferry {
    name: String,
    cabins: AtomicUsize,
}

#[cfg_attr(blood, blood::expose(traits = [Deref]))]
pub type SharedFerry = Arc<Ferry>;

/// Keeps the ferry. Its cabin is free again at the end.
#[cfg_attr(blood, blood::visible)]
pub struct Cabin(SharedFerry);

impl Ferry {
    pub fn shared(name: &str, cabins: usize) -> SharedFerry {
        Arc::new(Ferry { name: name.into(), cabins: AtomicUsize::new(cabins) })
    }
    /// What the caller gives is in the seat, or gone.
    pub fn take(self: Arc<Self>) -> Option<Cabin> {
        self.cabins.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1)).ok()?;
        Some(Cabin(self))
    }
    pub async fn take_later(self: Arc<Self>) -> Option<Cabin> {
        self.take()
    }
    pub fn sharers(self: &Arc<Self>) -> usize {
        Arc::strong_count(self)
    }
    pub fn label<'d>(self: &'d Arc<Self>) -> &'d str {
        &self.name
    }
    pub fn cabins(&self) -> usize {
        self.cabins.load(Relaxed)
    }
}

impl Cabin {
    pub fn ferry(&self) -> &SharedFerry {
        &self.0
    }
}

impl Drop for Cabin {
    fn drop(&mut self) {
        self.0.cabins.fetch_add(1, Relaxed);
    }
}
