//! A type without a size of its own, which only borrows and boxes lead to.

pub use std::ops::{Index, IndexMut};

/// Some of the items of a list.
#[repr(transparent)]
#[derive(Debug, PartialEq)]
pub struct Piece<T> {
    items: [T],
}

#[cfg_attr(blood, blood::expose(traits = [Index]))]
pub type PieceRef<'a, T> = &'a Piece<T>;

#[cfg_attr(blood, blood::expose(traits = [Index, IndexMut]))]
pub type PieceMut<'a, T> = &'a mut Piece<T>;

#[cfg_attr(blood, blood::expose(traits = [Index]))]
pub type PieceBox<T> = Box<Piece<T>>;

#[cfg_attr(blood, blood::expose)]
pub type Whole<T> = Items<T>;

/// A list that lends parts of itself.
pub struct Items<T> {
    items: Vec<T>,
}

impl<T> Items<T> {
    pub fn new() -> Self {
        Items { items: Vec::new() }
    }

    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    pub fn as_part(&self) -> &Piece<T> {
        Piece::new(&self.items)
    }

    pub fn as_mut_part(&mut self) -> &mut Piece<T> {
        Piece::new_mut(&mut self.items)
    }

    /// None if `from` is behind the end.
    pub fn from(&self, from: usize) -> Option<&Piece<T>> {
        self.items.get(from..).map(Piece::new)
    }

    pub fn into_part(self) -> Box<Piece<T>> {
        unsafe { Box::from_raw(Box::into_raw(self.items.into_boxed_slice()) as *mut Piece<T>) }
    }
}

impl<T> Piece<T> {
    fn new(items: &[T]) -> &Piece<T> {
        unsafe { &*(items as *const [T] as *const Piece<T>) }
    }

    fn new_mut(items: &mut [T]) -> &mut Piece<T> {
        unsafe { &mut *(items as *mut [T] as *mut Piece<T>) }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn at(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    pub fn at_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index)
    }

    pub fn split(&self, index: usize) -> (&Piece<T>, &Piece<T>) {
        let (a, b) = self.items.split_at(index);
        (Piece::new(a), Piece::new(b))
    }

    pub fn is_same(&self, other: &Piece<T>) -> bool {
        std::ptr::eq(self, other)
    }

    pub fn into_last(self: Box<Self>) -> Option<T> {
        unsafe { Box::from_raw(Box::into_raw(self) as *mut [T]) }.into_vec().pop()
    }
}

impl<T> Index<usize> for Piece<T> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        &self.items[index]
    }
}

impl<T> IndexMut<usize> for Piece<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.items[index]
    }
}
