//! A type without a size of its own, which only borrows and boxes lead to.

use crate::geom::DropCounter;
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

/// The type itself has the mark: its borrows and its box are `Strip.Ref`, `Strip.Mut` and `Strip.Box`.
#[cfg_attr(blood, blood::expose)]
pub type Strip<T: Clone> = Cells<T>;

/// The same with what is in it: nobody gives a type for it.
#[cfg_attr(blood, blood::expose)]
pub type Jars = Cells<Jar>;

#[repr(transparent)]
pub struct Cells<T> {
    cells: [T],
}

impl<T> Cells<T> {
    fn new(cells: &[T]) -> &Cells<T> {
        unsafe { &*(cells as *const [T] as *const Cells<T>) }
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn all(&self) -> &Cells<T> {
        self
    }

    pub fn all_mut(&mut self) -> &mut Cells<T> {
        self
    }

    pub fn first(&self) -> Option<&T> {
        self.cells.first()
    }

    pub fn first_mut(&mut self) -> Option<&mut T> {
        self.cells.first_mut()
    }

    pub fn rest(&self) -> Option<&Cells<T>> {
        self.cells.get(1..).map(Cells::new)
    }

    pub fn reverse(&mut self) {
        self.cells.reverse();
    }

    pub fn into_len(self: Box<Self>) -> usize {
        self.cells.len()
    }
}

/// Counts its drop.
#[cfg_attr(blood, blood::visible)]
pub struct Jar {
    label: String,
    counter: DropCounter,
}

impl Jar {
    pub fn label(&self) -> String {
        self.label.clone()
    }
}

impl Drop for Jar {
    fn drop(&mut self) {
        self.counter.count();
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn strip_of<T: Clone>(cells: Vec<T>) -> Box<Cells<T>> {
    strip_of_any(cells)
}

fn strip_of_any<T>(cells: Vec<T>) -> Box<Cells<T>> {
    unsafe { Box::from_raw(Box::into_raw(cells.into_boxed_slice()) as *mut Cells<T>) }
}

/// As many as both have.
#[cfg_attr(blood, blood::visible)]
pub fn strip_swap<T: Clone>(a: &mut Cells<T>, b: &mut Cells<T>) -> usize {
    a.cells.iter_mut().zip(&mut b.cells).map(|(a, b)| std::mem::swap(a, b)).count()
}

#[cfg_attr(blood, blood::visible)]
pub fn strip_lens<T: Clone>(a: &Cells<T>, b: Option<&Cells<T>>) -> (usize, usize) {
    (a.len(), b.map_or(0, Cells::len))
}

#[cfg_attr(blood, blood::visible)]
pub fn jars(count: usize, counter: &DropCounter) -> Box<Cells<Jar>> {
    strip_of_any((0..count).map(|n| Jar { label: format!("jar {n}"), counter: counter.another() }).collect())
}

/// Laid out as Rust likes, which Blood cannot read where it is.
#[derive(Debug, PartialEq)]
#[cfg_attr(blood, blood::visible)]
pub struct FormRow {
    pub small: u8,
    pub large: u64,
    pub last: u8,
}

/// The sums of the fields, and how many rows there are.
#[cfg_attr(blood, blood::visible)]
pub fn sum_rows(rows: &[FormRow], more: Option<&[FormRow]>) -> (u64, usize) {
    let all = rows.iter().chain(more.unwrap_or_default());
    all.fold((0, 0), |(sum, n), row| (sum + row.small as u64 * 1000 + row.large * 10 + row.last as u64, n + 1))
}

#[cfg_attr(blood, blood::visible)]
pub fn turn_rows(rows: &mut [FormRow]) {
    rows.reverse();
    rows.iter_mut().for_each(|row| row.large += 1);
}

#[cfg_attr(blood, blood::visible)]
pub struct FormRows(Vec<FormRow>);

impl FormRows {
    pub fn new(rows: &[FormRow]) -> Self {
        FormRows(rows.iter().map(|row| FormRow { ..*row }).collect())
    }

    /// Blood gets a list of copies.
    pub fn from(&self, at: usize) -> Option<&[FormRow]> {
        self.0.get(at..)
    }
}
