//! Enums that hold objects, borrows or values of Blood: `variant` takes one apart.

use std::sync::atomic::{AtomicI64, Ordering};

/// How many tokens there are.
static LIVE: AtomicI64 = AtomicI64::new(0);

#[cfg_attr(blood, blood::visible)]
pub struct Token(u32);

impl Token {
    pub fn new(number: u32) -> Self {
        LIVE.fetch_add(1, Ordering::SeqCst);
        Token(number)
    }

    pub fn number(&self) -> u32 {
        self.0
    }
}

impl Drop for Token {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn live_tokens() -> i64 {
    LIVE.load(Ordering::SeqCst)
}

/// A map of one place, whose entry is that of `std`.
pub struct Slot<K, V>(Option<(K, V)>);

pub enum Place<'a, K, V> {
    Taken(Taken<'a, K, V>),
    Free(Free<'a, K, V>),
}

pub struct Taken<'a, K, V>(&'a mut (K, V));
pub struct Free<'a, K, V>(&'a mut Option<(K, V)>, K);

#[cfg_attr(blood, blood::expose)]
pub type OneSlot<K: PartialEq, V> = Slot<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type SlotPlace<'a, K: PartialEq, V> = Place<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type TakenPlace<'a, K: PartialEq, V> = Taken<'a, K, V>;
#[cfg_attr(blood, blood::expose)]
pub type FreePlace<'a, K: PartialEq, V> = Free<'a, K, V>;

impl<K: PartialEq, V> Slot<K, V> {
    pub fn new() -> Self {
        Slot(None)
    }

    /// Free as well if there is another key, which goes then.
    pub fn place(&mut self, key: K) -> Place<'_, K, V> {
        if self.0.as_ref().is_some_and(|(k, _)| *k == key) {
            Place::Taken(Taken(self.0.as_mut().unwrap()))
        } else {
            Place::Free(Free(&mut self.0, key))
        }
    }

    pub fn value(&self) -> Option<&V> {
        self.0.as_ref().map(|(_, v)| v)
    }
}

impl<'a, K, V> Taken<'a, K, V> {
    pub fn get(&self) -> &V {
        &self.0.1
    }

    pub fn swap(&mut self, value: V) -> V {
        std::mem::replace(&mut self.0.1, value)
    }
}

impl<'a, K, V> Free<'a, K, V> {
    pub fn key(&self) -> &K {
        &self.1
    }

    pub fn fill(self, value: V) {
        *self.0 = Some((self.1, value));
    }
}

/// What a variant can hold besides one object.
#[non_exhaustive]
pub enum Answer<T> {
    Nothing,
    Value(T),
    Both(Token, T),
    Named { token: Token, name: String, count: Option<u32> },
    Tokens(Token, Token),
}

#[cfg_attr(blood, blood::expose)]
pub type AnswerOf<T> = Answer<T>;

#[cfg_attr(blood, blood::visible)]
pub fn answer<T>(kind: u32, value: T) -> AnswerOf<T> {
    match kind {
        0 => Answer::Nothing,
        1 => Answer::Value(value),
        2 => Answer::Both(Token::new(2), value),
        3 => Answer::Named { token: Token::new(3), name: "three".into(), count: Some(33) },
        _ => Answer::Tokens(Token::new(4), Token::new(5)),
    }
}

/// Borrows alone: the enum is copied freely, and so is what it holds.
#[derive(Clone, Copy)]
#[cfg_attr(blood, blood::visible)]
pub enum Seen<'a> {
    Word(&'a str),
    Token(&'a Token),
    Numbers(&'a [u32]),
}

#[cfg_attr(blood, blood::visible)]
pub fn see<'a>(text: &'a str, token: &'a Token, numbers: &'a [u32], kind: u32) -> Seen<'a> {
    match kind {
        0 => Seen::Word(text),
        1 => Seen::Token(token),
        _ => Seen::Numbers(numbers),
    }
}
