//! A type without a size of its own, which only borrows and boxes lead to.

pub use std::ops::{Index, IndexMut};

/// Some of the items of a list.
#[repr(transparent)]
#[derive(Debug, PartialEq)]
pub struct Part<T> {
    items: [T],
}

#[cfg_attr(blood, blood::expose(traits = [Index]))]
pub type PartRef<'a, T> = &'a Part<T>;

#[cfg_attr(blood, blood::expose(traits = [Index, IndexMut]))]
pub type PartMut<'a, T> = &'a mut Part<T>;

#[cfg_attr(blood, blood::expose(traits = [Index]))]
pub type PartBox<T> = Box<Part<T>>;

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

    pub fn as_part(&self) -> &Part<T> {
        Part::new(&self.items)
    }

    pub fn as_mut_part(&mut self) -> &mut Part<T> {
        Part::new_mut(&mut self.items)
    }

    /// None if `from` is behind the end.
    pub fn from(&self, from: usize) -> Option<&Part<T>> {
        self.items.get(from..).map(Part::new)
    }

    pub fn into_part(self) -> Box<Part<T>> {
        unsafe { Box::from_raw(Box::into_raw(self.items.into_boxed_slice()) as *mut Part<T>) }
    }
}

impl<T> Part<T> {
    fn new(items: &[T]) -> &Part<T> {
        unsafe { &*(items as *const [T] as *const Part<T>) }
    }

    fn new_mut(items: &mut [T]) -> &mut Part<T> {
        unsafe { &mut *(items as *mut [T] as *mut Part<T>) }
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

    pub fn split(&self, index: usize) -> (&Part<T>, &Part<T>) {
        let (a, b) = self.items.split_at(index);
        (Part::new(a), Part::new(b))
    }

    pub fn is_same(&self, other: &Part<T>) -> bool {
        std::ptr::eq(self, other)
    }

    pub fn into_last(self: Box<Self>) -> Option<T> {
        unsafe { Box::from_raw(Box::into_raw(self) as *mut [T]) }.into_vec().pop()
    }
}

impl<T> Index<usize> for Part<T> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        &self.items[index]
    }
}

impl<T> IndexMut<usize> for Part<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.items[index]
    }
}
