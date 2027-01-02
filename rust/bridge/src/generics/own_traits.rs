//! Traits that types of Blood implement themselves, as `impl slotmap::Key for MyKey` in Rust.

use std::ops::Add;

/// What a card is worth.
#[cfg_attr(blood, blood::visible)]
pub trait Card: Ord {
    fn rank(&self) -> u32;
    fn title(&self, lang: &str, short: bool) -> String;
    fn beats(&self, other: &Self) -> bool {
        self.rank() > other.rank()
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn best<C: Card>(cards: Vec<C>) -> Option<C> {
    cards.into_iter().reduce(|a, b| if b.beats(&a) { b } else { a })
}

#[cfg_attr(blood, blood::visible)]
pub fn titles<C: Card>(cards: &[C], lang: &str) -> String {
    let mut cards: Vec<&C> = cards.iter().collect();
    cards.sort();
    cards.iter().map(|card| card.title(lang, cards.len() > 2)).collect::<Vec<_>>().join(", ")
}

/// A card of Rust's own.
#[cfg_attr(blood, blood::visible)]
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Ace(Box<u32>);

impl Ace {
    pub fn new(rank: u32) -> Self {
        Ace(Box::new(rank))
    }

    /// What the trait's function gives.
    pub fn worth(&self) -> u32 {
        self.rank()
    }
}

impl Card for Ace {
    fn rank(&self) -> u32 {
        *self.0
    }

    fn title(&self, _: &str, _: bool) -> String {
        "ace".into()
    }
}

/// Keeps cards, and asks each much later.
pub struct Deck<C>(Vec<C>);

#[cfg_attr(blood, blood::expose)]
pub type DeckOf<C: Card> = Deck<C>;

impl<C: Card> Deck<C> {
    pub fn new() -> Self {
        Deck(Vec::new())
    }
    pub fn add(&mut self, card: C) {
        self.0.push(card);
    }
    pub fn total(&self) -> u32 {
        self.0.iter().map(C::rank).sum()
    }
    /// On another thread.
    pub fn title(&self, at: usize) -> Option<String>
    where
        C: Sync,
    {
        std::thread::scope(|scope| scope.spawn(|| self.0.get(at).map(|card| card.title("en", false))).join().unwrap())
    }
}

/// What can be added up and split.
#[cfg_attr(blood, blood::visible)]
pub trait Amount: Sized {
    fn plus(self, other: Self) -> Self;
    fn halve(&mut self, times: u8);
    fn split(self) -> (Self, Self);
    fn less(&self, other: &Self) -> Option<Self>;
    fn order(&self, by: Option<i16>, other: &Self) -> std::cmp::Ordering;
}

#[cfg_attr(blood, blood::visible)]
pub fn whole_amount<A: Amount>(all: Vec<A>) -> Option<A> {
    all.into_iter().reduce(A::plus)
}

#[cfg_attr(blood, blood::visible)]
pub fn amount_halves<A: Amount>(mut amount: A, times: u8) -> (A, A) {
    amount.halve(times);
    amount.split()
}

#[cfg_attr(blood, blood::visible)]
pub fn difference<A: Amount>(a: A, b: A) -> Option<A> {
    if a.order(Some(1), &b).is_lt() { b.less(&a) } else { a.less(&b) }
}

/// Rust's own trait for a sum, which has an argument: it follows from that of Blood.
#[cfg(blood)]
impl<const N: usize, const P: usize> Add for crate::__blood_any::Any<N, P>
where
    Self: Amount,
{
    type Output = Self;
    fn add(self, other: Self) -> Self {
        self.plus(other)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn twice_and<A: Add<A, Output = A> + Clone>(a: A, b: A) -> A {
    a.clone() + b + a
}

/// Only what is copied can have it.
#[cfg_attr(blood, blood::visible)]
pub trait Indexed: Copy + Eq {
    fn index(self) -> usize;
}

#[cfg_attr(blood, blood::visible)]
pub fn same_slot<H: Indexed>(a: H, b: H) -> bool {
    a == b || a.index() == b.index()
}

/// A trait of another crate, with a name of its own here.
#[cfg_attr(blood, blood::expose)]
pub use plainlib::Measured as Sized2;
#[cfg_attr(blood, blood::expose)]
pub use plainlib::large;
