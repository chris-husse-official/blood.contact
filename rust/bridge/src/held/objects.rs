//! Objects with one owner, in lists, maps, boxes and the like: each moves with what holds it, and is dropped once.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Knows how many of its items are alive.
#[cfg_attr(blood, blood::visible)]
pub struct HeldYard(Arc<AtomicU64>);

impl HeldYard {
    pub fn new() -> Self {
        HeldYard(Arc::default())
    }
    pub fn item(&self, number: u32) -> HeldItem {
        self.0.fetch_add(1, Relaxed);
        HeldItem { yard: self.0.clone(), number, tail: 7 }
    }
    pub fn alive(&self) -> u64 {
        self.0.load(Relaxed)
    }
    pub fn items(&self, n: u32) -> Vec<HeldItem> {
        (0..n).map(|i| self.item(i)).collect()
    }
    pub fn items_or(&self, n: u32) -> Result<Vec<HeldItem>, String> {
        let items = self.items(n);
        if n > 3 { Err(format!("{n} are too many")) } else { Ok(items) }
    }
    pub fn by_number(&self, n: u32) -> HashMap<u32, HeldItem> {
        (0..n).map(|i| (i, self.item(i))).collect()
    }
    pub fn boxed(&self) -> Box<HeldItem> {
        Box::new(self.item(5))
    }
    /// Every second one is none.
    pub fn some(&self, n: u32) -> Vec<(String, Option<HeldItem>, Result<HeldItem, u8>)> {
        (0..n)
            .map(|i| {
                let other = if i % 2 == 0 { Err(i as u8) } else { Ok(self.item(10 * i)) };
                (format!("no. {i}"), (i % 2 == 0).then(|| self.item(i)), other)
            })
            .collect()
    }
}

/// Its size is no multiple of a word, and it says so if it is dropped after a panic.
#[cfg_attr(blood, blood::visible)]
pub struct HeldItem {
    yard: Arc<AtomicU64>,
    number: u32,
    tail: u8,
}

impl HeldItem {
    pub fn number(&self) -> u32 {
        assert_eq!(self.tail, 7);
        self.number
    }
    pub fn renumber(&mut self, number: u32) {
        self.number = number;
    }
}

impl Drop for HeldItem {
    fn drop(&mut self) {
        let left = self.yard.fetch_sub(1, Relaxed) - 1;
        if std::thread::panicking() {
            eprintln!("item {} dropped, {left} left", self.number);
        }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn end_items(items: Vec<HeldItem>) -> u32 {
    items.iter().map(HeldItem::number).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn turned_items(mut items: Vec<HeldItem>) -> Vec<HeldItem> {
    items.reverse();
    items
}

/// The first of each list. The others end here.
#[cfg_attr(blood, blood::visible)]
pub fn first_items(named: BTreeMap<String, Vec<HeldItem>>) -> VecDeque<(String, HeldItem)> {
    named.into_iter().filter_map(|(name, items)| Some((name, items.into_iter().next()?))).collect()
}

/// Several arguments with objects in them, in turn with others.
#[cfg_attr(blood, blood::visible)]
pub fn joined_items(
    first: Vec<HeldItem>,
    name: &str,
    one: HeldItem,
    more: Option<Vec<HeldItem>>,
    boxed: Box<HeldItem>,
    last: (u8, Result<HeldItem, String>),
) -> String {
    let numbers: Vec<_> = first.iter().chain([&one]).chain(more.iter().flatten()).chain([&*boxed]).map(HeldItem::number).collect();
    format!("{name} {numbers:?} {} {:?}", last.0, last.1.as_ref().map(HeldItem::number))
}

#[cfg_attr(blood, blood::visible)]
pub fn panic_with_items(items: Vec<HeldItem>, at: u32) -> Vec<HeldItem> {
    items.into_iter().inspect(|item| assert!(item.number() != at, "no item {at}")).collect()
}

/// Gives back what it has no room for.
#[cfg_attr(blood, blood::visible)]
pub fn stored(mut items: Vec<HeldItem>, room: u32) -> Result<u32, Vec<HeldItem>> {
    let rest = items.split_off(items.len().min(room as usize));
    if rest.is_empty() { Ok(end_items(items)) } else { Err(rest) }
}

/// Gives the closure all items, and ends what it gives back.
#[cfg_attr(blood, blood::visible)]
pub fn sorted_out(yard: &HeldYard, n: u32, f: impl FnOnce(Vec<HeldItem>) -> Vec<HeldItem>) -> u32 {
    end_items(f(yard.items(n)))
}

#[cfg_attr(blood, blood::visible)]
pub fn sorted_out_or(
    yard: &HeldYard,
    f: impl Fn(Vec<HeldItem>) -> Result<Vec<HeldItem>, String>,
) -> Result<Vec<HeldItem>, String> {
    f(yard.items(3))
}

#[cfg_attr(blood, blood::visible)]
pub async fn items_later(mut items: Vec<HeldItem>) -> Vec<HeldItem> {
    std::future::ready(()).await;
    items.pop();
    items
}

/// Only its own thread may have it.
#[cfg_attr(blood, blood::visible)]
pub struct HeldTied(Rc<u32>);

impl HeldTied {
    pub fn others(&self) -> u32 {
        Rc::strong_count(&self.0) as u32 - 1
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn tied(n: u32) -> Vec<HeldTied> {
    let first = Rc::new(n);
    (0..n).map(|_| HeldTied(first.clone())).collect()
}

/// Without any bytes, but with an end.
#[cfg_attr(blood, blood::visible)]
pub struct HeldEmpty(());

static ENDED: AtomicU64 = AtomicU64::new(0);

impl Drop for HeldEmpty {
    fn drop(&mut self) {
        ENDED.fetch_add(1, Relaxed);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn empties(before: Vec<HeldEmpty>, more: u32) -> Vec<HeldEmpty> {
    before.into_iter().chain((0..more).map(|_| HeldEmpty(()))).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn ended_empties() -> u64 {
    ENDED.load(Relaxed)
}

/// A list with a name is one of these in what holds more.
#[cfg_attr(blood, blood::expose)]
pub type HeldHeap = Vec<crate::calls::Item>;

#[cfg_attr(blood, blood::visible)]
pub fn held_heaps(piles: Vec<Vec<crate::calls::Item>>) -> Vec<(usize, Vec<crate::calls::Item>)> {
    piles.into_iter().rev().map(|pile| (pile.len(), pile)).collect()
}

// ---- slices of objects

#[cfg_attr(blood, blood::visible)]
pub fn numbers_of(items: &[HeldItem]) -> Vec<u32> {
    items.iter().map(HeldItem::number).collect()
}

/// Which one has the largest number.
#[cfg_attr(blood, blood::visible)]
pub fn largest_of(items: &[HeldItem], others: Option<&[HeldItem]>) -> Option<usize> {
    let all = items.iter().chain(others.unwrap_or_default());
    all.enumerate().max_by_key(|(_, item)| item.number()).map(|(i, _)| i)
}

/// Sorts them, puts a new one in the place of the first, and can panic on the way.
#[cfg_attr(blood, blood::visible)]
pub fn sort_items(items: &mut [HeldItem], yard: &HeldYard, panics: bool) -> u32 {
    items.sort_by_key(|item| item.number);
    let Some(first) = items.first_mut() else { return 0 };
    let old = std::mem::replace(first, yard.item(100));
    assert!(!panics, "in the middle of it");
    old.number()
}

#[cfg_attr(blood, blood::visible)]
pub fn others_of(tied: &[HeldTied]) -> u32 {
    tied.iter().map(HeldTied::others).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn count_empties(all: &[HeldEmpty], more: &mut [HeldEmpty]) -> usize {
    more.reverse();
    all.len() + more.len()
}

/// Lends its items.
#[cfg_attr(blood, blood::visible)]
pub struct HeldShelf(Vec<HeldItem>, Vec<HeldTied>);

impl HeldShelf {
    pub fn new(yard: &HeldYard, n: u32) -> Self {
        HeldShelf(yard.items(n), tied(n))
    }
    pub fn items(&self) -> &[HeldItem] {
        &self.0
    }
    pub fn tied(&self) -> &[HeldTied] {
        &self.1
    }
    /// None if there are not that many.
    pub fn items_from(&self, at: usize) -> Option<&[HeldItem]> {
        self.0.get(at..)
    }
    pub fn apart(&self, at: usize) -> (&[HeldItem], &[HeldItem]) {
        self.0.split_at(at)
    }
    pub fn add(&mut self, item: HeldItem) {
        self.0.push(item);
    }
    pub fn items_mut(&mut self) -> &mut [HeldItem] {
        &mut self.0
    }
    pub fn items_mut_from(&mut self, at: usize) -> Option<&mut [HeldItem]> {
        self.0.get_mut(at..)
    }
    pub fn apart_mut(&mut self, at: usize) -> (&mut [HeldItem], &mut [HeldItem]) {
        self.0.split_at_mut(at)
    }
    pub fn each_two_mut(&mut self, mut f: impl FnMut(&mut [HeldItem])) {
        self.0.chunks_mut(2).for_each(|two| f(two))
    }
    pub fn each_two(&self, mut f: impl FnMut(&[HeldItem]) -> u32) -> u32 {
        self.0.windows(2).map(|two| f(two)).sum()
    }
}

/// One with a value of Blood's in it.
pub struct Labelled<T> {
    value: T,
    number: u16,
}

#[cfg_attr(blood, blood::expose)]
pub type HeldLabelled<T> = Labelled<T>;

impl<T> Labelled<T> {
    /// Gives back the one before.
    pub fn relabel(&mut self, value: T) -> T {
        std::mem::replace(&mut self.value, value)
    }
    pub fn value(&self) -> &T {
        &self.value
    }
    pub fn into_value(self) -> T {
        self.value
    }
    pub fn number(&self) -> u16 {
        self.number
    }
}

pub struct Pile<T>(Vec<Labelled<T>>);

#[cfg_attr(blood, blood::expose)]
pub type HeldPile<T> = Pile<T>;

impl<T> Pile<T> {
    pub fn new() -> Self {
        Pile(Vec::new())
    }
    pub fn put(&mut self, value: T) {
        let number = self.0.len() as u16;
        self.0.push(Labelled { value, number });
    }
    pub fn all(&self) -> &[Labelled<T>] {
        &self.0
    }
    pub fn all_mut(&mut self) -> &mut [Labelled<T>] {
        &mut self.0
    }
}

impl<T> Pile<T> {
    /// Takes all of them out.
    pub fn empty(&mut self) -> Vec<Labelled<T>> {
        std::mem::take(&mut self.0)
    }
    pub fn fill(&mut self, all: Vec<Labelled<T>>) {
        self.0.extend(all)
    }
    /// The one before each, if there is one.
    pub fn in_pairs(&mut self) -> Vec<(String, Labelled<T>, Option<Labelled<T>>)> {
        let mut all = self.empty().into_iter();
        let mut pairs = Vec::new();
        while let Some(one) = all.next() {
            pairs.push((format!("from {}", one.number), one, all.next()));
        }
        pairs
    }
    pub fn empty_or(&mut self, most: usize) -> Result<Vec<Labelled<T>>, String> {
        let all = self.empty();
        if all.len() > most { Err(format!("{} are too many", all.len())) } else { Ok(all) }
    }
    pub fn fill_by(&mut self, mut f: impl FnMut(Vec<Labelled<T>>) -> Vec<Labelled<T>>) {
        let all = self.empty();
        self.0 = f(all);
    }
    pub fn fill_and_panic(&mut self, all: Vec<Labelled<T>>) {
        panic!("with {} of them", self.0.len() + all.len())
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn held_label<T>(value: T, number: u16) -> Labelled<T> {
    Labelled { value, number }
}

/// The type parameters are others than those of the type, and in another order.
#[cfg_attr(blood, blood::visible)]
pub fn held_labels<A, B>(a: A, b: B) -> (Vec<Labelled<B>>, Vec<Labelled<A>>) {
    (vec![Labelled { value: b, number: 1 }], vec![Labelled { value: a, number: 2 }])
}

#[cfg_attr(blood, blood::visible)]
pub async fn held_labels_later<T: Send + 'static>(all: Vec<Labelled<T>>) -> Vec<Labelled<T>> {
    all.into_iter().rev().collect()
}

/// A number that says what it counts, and holds none of it.
pub struct Mark<T>(u16, std::marker::PhantomData<fn() -> T>);

impl<T> Clone for Mark<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Mark<T> {}

#[cfg_attr(blood, blood::expose)]
pub type HeldMark<T> = Mark<T>;

impl<T> Mark<T> {
    pub fn number(&self) -> u16 {
        self.0
    }
}

impl<T> Pile<T> {
    pub fn marks(&self) -> Vec<Mark<T>> {
        self.0.iter().map(|one| Mark(one.number, std::marker::PhantomData)).collect()
    }
    pub fn marked(&self, marks: Vec<Mark<T>>) -> u32 {
        self.0.iter().filter(|one| marks.iter().any(|mark| mark.0 == one.number)).count() as u32
    }
    pub fn marked_of(&self, marks: &[Mark<T>]) -> u32 {
        self.marked(marks.to_vec())
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn held_by_thread<T: Send + 'static>(
    all: Vec<Labelled<T>>,
    f: Box<dyn FnOnce(Vec<Labelled<T>>) -> Vec<Labelled<T>> + Send>,
) -> Vec<Labelled<T>> {
    std::thread::spawn(move || f(all)).join().unwrap_or_default()
}
