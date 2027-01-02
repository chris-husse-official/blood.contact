//! Results that borrow from a type that the mark picks: what a store lends through a context.

/// Holds the bytes for everything that leads into it.
#[cfg_attr(blood, blood::visible)]
pub struct Store {
    bytes: Vec<u64>,
}

impl Store {
    pub fn new(len: usize) -> Self {
        Store { bytes: (0..len as u64).collect() }
    }
}

pub struct Context<'a>(&'a Store);

pub struct ContextMut<'a>(&'a mut Store);

impl<'a> From<&'a Store> for Context<'a> {
    fn from(store: &'a Store) -> Self {
        Context(store)
    }
}

impl<'a> From<&'a mut Store> for ContextMut<'a> {
    fn from(store: &'a mut Store) -> Self {
        ContextMut(store)
    }
}

/// What can lend a part of itself, which its type says.
pub trait Lends {
    type Lent;
    fn lend(self, at: usize) -> Self::Lent;
}

impl<'a> Lends for &'a Store {
    type Lent = Option<&'a [u64]>;
    fn lend(self, at: usize) -> Self::Lent {
        self.bytes.get(at..)
    }
}

/// A place in a store, which has nothing itself.
pub struct Place<T> {
    at: T,
}

#[cfg_attr(blood, blood::expose(with = [data(store = &Store), data_mut(store = &mut Store), rest(L = &Store)]))]
pub type StorePlace = Place<usize>;

impl<T: Copy + Into<usize>> Place<T> {
    pub fn data<'a>(&self, store: impl Into<Context<'a>>) -> &'a [u64] {
        &store.into().0.bytes[self.at.into()..]
    }
    pub fn data_mut<'a>(&self, store: impl Into<ContextMut<'a>>) -> &'a mut [u64] {
        &mut store.into().0.bytes[self.at.into()..]
    }
    pub fn rest<L: Lends>(&self, store: L) -> L::Lent {
        store.lend(self.at.into())
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn store_place(at: usize) -> Place<usize> {
    Place { at }
}
