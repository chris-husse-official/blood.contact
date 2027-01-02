//! What borrows look like at their edges: references to objects, results that borrow from several parameters,
//! `Option`s of borrows, and an iterator over references.

mod back;
mod behind;
mod changed_place;
mod changed_value;
mod failed;
mod forever;
mod generic;
mod given;
mod open;
mod picked;
mod small;
mod stored;
mod texts;
mod twice;
mod wide;

use std::cell::RefCell;
use std::cmp::Ordering;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub use back::*;
pub use behind::*;
pub use changed_place::*;
pub use changed_value::*;
pub use failed::*;
pub use forever::*;
pub use generic::*;
pub use given::*;
pub use open::*;
pub use picked::*;
pub use small::*;
pub use stored::*;
pub use texts::*;
pub use twice::*;
pub use wide::*;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub struct LendTree {
    name: String,
    sizes: Vec<u32>,
    place: LendPlace,
    kids: Vec<LendTree>,
}

/// Plain, and not `Copy` in Rust.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub struct LendPlace {
    pub row: usize,
    pub kind: LendKind,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub enum LendKind {
    Leaf,
    Branch { kids: u32, weight: Option<f64> },
}

impl LendTree {
    pub fn new(name: &str, sizes: &[u32]) -> LendTree {
        LendTree {
            name: name.into(),
            sizes: sizes.into(),
            place: LendPlace { row: name.len(), kind: LendKind::Leaf },
            kids: Vec::new(),
        }
    }
    pub fn push(&mut self, kid: LendTree) {
        self.kids.push(kid);
        self.place.kind = LendKind::Branch { kids: self.kids.len() as u32, weight: Some(0.5) };
    }
    pub fn push_some(&mut self, kid: Option<LendTree>) -> bool {
        kid.map(|kid| self.push(kid)).is_some()
    }
    pub fn kid(&self, i: usize) -> Option<&LendTree> {
        self.kids.get(i)
    }
    pub fn last(&self) -> &LendTree {
        self.kids.last().map_or(self, LendTree::last)
    }
    pub fn find(&self, name: &str) -> Result<&LendTree, LendKind> {
        self.walk().find(|t| t.name == name).ok_or(LendKind::Leaf)
    }
    // What is behind these `&` crosses as a view, or as a copy if it is plain.
    pub fn name(&self) -> &String {
        &self.name
    }
    pub fn sizes(&self) -> &Vec<u32> {
        &self.sizes
    }
    pub fn place(&self) -> &LendPlace {
        &self.place
    }
    pub fn first_size(&self) -> Option<&u32> {
        self.sizes.first()
    }
    pub fn walk(&self) -> Walk<'_> {
        WALKS.fetch_add(1, Relaxed);
        Walk { todo: vec![self] }
    }
    /// The trees below this one with more sizes than `than`. In Rust alone, the result could be `impl Iterator`.
    pub fn larger_kids(&self, than: usize) -> Filtered<'_> {
        Box::new(self.walk().skip(1).filter(move |tree| tree.sizes.len() > than))
    }
    /// The kids themselves, taken out of the tree.
    pub fn into_kids(self) -> IntoKids {
        IntoKids { kids: self.kids.into_iter() }
    }
    // Whoever has one of these is the only one to use the tree.
    pub fn rename(&mut self, name: &str) -> &mut LendTree {
        self.name = name.into();
        self
    }
    pub fn kid_mut(&mut self, i: usize) -> Option<&mut LendTree> {
        self.kids.get_mut(i)
    }
    pub fn kids_mut(&mut self) -> KidsMut<'_> {
        self.kids.iter_mut()
    }
    pub fn drain(&mut self) -> Drained<'_> {
        self.kids.drain(..)
    }
    pub fn pruned(&mut self, than: usize) -> &[u32] {
        self.sizes.retain(|size| *size as usize > than);
        &self.sizes
    }
    pub fn edit(&mut self) -> Edit<'_> {
        Edit { tree: self }
    }
    /// Either of two that Rust may lend.
    pub fn is_same(&self, other: &LendTree) -> bool {
        std::ptr::eq(self, other)
    }
    pub fn by_size(&self, other: &LendTree) -> Ordering {
        self.sizes.len().cmp(&other.sizes.len())
    }
}

/// A tree and everything below it, from the top.
#[cfg_attr(blood, blood::visible)]
pub struct Walk<'t> {
    todo: Vec<&'t LendTree>,
}

/// Any iterator over trees.
#[cfg_attr(blood, blood::expose(methods = [next]))]
pub type Filtered<'t> = Box<dyn Iterator<Item = &'t LendTree> + 't>;

/// The kids, to be changed.
#[cfg_attr(blood, blood::expose(methods = [next]))]
pub type KidsMut<'t> = std::slice::IterMut<'t, LendTree>;

/// The kids on their way out. The tree has none of them any more, not even those that nobody asks for.
#[cfg_attr(blood, blood::expose(methods = [next]))]
pub type Drained<'t> = std::vec::Drain<'t, LendTree>;

/// A value that holds the `&mut` itself.
#[cfg_attr(blood, blood::visible)]
pub struct Edit<'t> {
    tree: &'t mut LendTree,
}

impl<'t> Edit<'t> {
    pub fn add(&mut self, name: &str) {
        self.tree.push(LendTree::new(name, &[]));
    }
    pub fn done(self) -> &'t LendTree {
        self.tree
    }
}

/// Its text can change through `&`, so what `text` lends would be gone if anyone called `set` meanwhile.
#[cfg_attr(blood, blood::visible)]
pub struct Note {
    text: RefCell<String>,
}

impl Note {
    pub fn new(text: &str) -> Note {
        Note { text: RefCell::new(text.into()) }
    }
    pub fn text(&mut self) -> &str {
        self.text.get_mut()
    }
    pub fn set(&self, text: &str) {
        *self.text.borrow_mut() = text.into();
    }
}

static WALKS: AtomicUsize = AtomicUsize::new(0);

impl Drop for Walk<'_> {
    fn drop(&mut self) {
        WALKS.fetch_sub(1, Relaxed);
    }
}

/// How many walks have not been dropped yet.
#[cfg_attr(blood, blood::visible)]
pub fn open_walks() -> usize {
    WALKS.load(Relaxed)
}

impl<'t> Walk<'t> {
    /// Ends the walk. The result outlives it.
    pub fn into_next(self) -> Option<&'t LendTree> {
        self.todo.last().copied()
    }
}

impl<'t> Iterator for Walk<'t> {
    type Item = &'t LendTree;
    fn next(&mut self) -> Option<&'t LendTree> {
        let tree = self.todo.pop()?;
        self.todo.extend(tree.kids.iter().rev());
        Some(tree)
    }
}

/// An iterator whose items are objects of their own.
#[cfg_attr(blood, blood::visible)]
pub struct IntoKids {
    kids: std::vec::IntoIter<LendTree>,
}

impl Iterator for IntoKids {
    type Item = LendTree;
    fn next(&mut self) -> Option<LendTree> {
        self.kids.next()
    }
}

/// An iterator whose items borrow from the iterator itself, so that each is gone with the next.
#[cfg_attr(blood, blood::visible)]
pub struct Paths<'t> {
    walk: Walk<'t>,
    path: String,
}

impl<'t> Paths<'t> {
    pub fn next(&mut self) -> Option<&str> {
        let name = self.walk.next()?.name();
        self.path = format!("{}/{name}", self.path);
        Some(&self.path)
    }
}

impl LendTree {
    pub fn paths(&self) -> Paths<'_> {
        Paths { walk: self.walk(), path: String::new() }
    }
}

// ---- results that borrow from several parameters

#[cfg_attr(blood, blood::visible)]
pub fn larger<'a>(a: &'a LendTree, b: &'a LendTree) -> &'a LendTree {
    if a.sizes.len() >= b.sizes.len() {
        a
    } else {
        b
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn longer<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() {
        a
    } else {
        b
    }
}

/// Two lifetimes, and a value that is `Copy`.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Named<'n, 't> {
    name: &'n str,
    tree: &'t LendTree,
}

impl<'n, 't> Named<'n, 't> {
    pub fn new(name: &'n str, tree: &'t LendTree) -> Named<'n, 't> {
        Named { name, tree }
    }
    pub fn name(&self) -> &'n str {
        self.name
    }
    pub fn tree(&self) -> &'t LendTree {
        self.tree
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn unit() -> &'static str {
    "bytes"
}

// ---- parameters that may be absent

#[cfg_attr(blood, blood::visible)]
pub fn describe(
    text: Option<&str>,
    sizes: Option<&[u32]>,
    tree: Option<&LendTree>,
    named: Option<Named<'_, '_>>,
    n: Option<u8>,
) -> String {
    format!("{text:?} {sizes:?} {:?} {:?} {n:?}", tree.map(LendTree::name), named.map(|n| n.name))
}

#[cfg_attr(blood, blood::visible)]
pub fn text_or<'a>(text: Option<&'a str>, other: &'a str) -> &'a str {
    text.unwrap_or(other)
}

#[cfg_attr(blood, blood::visible)]
pub fn kid_of<'a>(tree: Option<&'a LendTree>) -> Option<&'a LendTree> {
    tree?.kid(0)
}

#[cfg_attr(blood, blood::visible)]
pub fn tree_of<'t>(named: Option<Named<'_, 't>>) -> Option<&'t LendTree> {
    Some(named?.tree)
}

/// The tree below all that is left of the walk: an object that borrows, which may be absent.
#[cfg_attr(blood, blood::visible)]
pub fn rest_of<'t>(walk: Option<Walk<'t>>) -> Option<&'t LendTree> {
    walk?.last()
}

/// Two of them, next to other parameters, and the result borrows from one.
#[cfg_attr(blood, blood::visible)]
pub fn next_of<'t>(skip: u64, walk: Option<Walk<'t>>, other: Option<Walk<'_>>) -> Option<&'t LendTree> {
    drop(other);
    walk?.nth(skip as usize)
}

/// A `&mut` that is no `self`.
#[cfg_attr(blood, blood::visible)]
pub fn add_kid(tree: &mut LendTree, name: &str) {
    tree.push(LendTree::new(name, &[]));
}
