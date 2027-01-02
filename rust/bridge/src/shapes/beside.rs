//! Data of any size next to what has one owner or borrows: in a tuple, and in a variant.

use super::fields::FieldPart;
use std::collections::BTreeMap;

/// An object with a type parameter: it is in no stream.
pub struct Bag<T>(Vec<T>);

#[cfg_attr(blood, blood::expose)]
pub type BesideBag<T> = Bag<T>;

impl<T> Bag<T> {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn into_all(self) -> Vec<T> {
        self.0
    }
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn beside_object(number: u32, text: &str) -> Result<(FieldPart, Vec<String>), Vec<String>> {
    if number == 0 { Err(words(text)) } else { Ok((FieldPart::new(number), words(text))) }
}

#[cfg_attr(blood, blood::visible)]
pub fn beside_bag<T>(one: T, text: &str) -> (BesideBag<T>, Vec<String>) {
    (Bag(vec![one]), words(text))
}

/// What is lent, and a list.
#[cfg_attr(blood, blood::visible)]
pub fn beside_text(text: &str) -> (&str, Vec<String>) {
    (text.trim(), words(text))
}

/// Two of any size, with a borrow between them, and as much as one may want.
#[cfg_attr(blood, blood::visible)]
pub fn beside_two(text: &str, times: usize) -> (Vec<String>, &str, BTreeMap<String, u32>) {
    let mut count = BTreeMap::new();
    words(text).into_iter().for_each(|word| *count.entry(word).or_insert(0) += 1);
    (words(&text.repeat(times)), text.trim(), count)
}

#[cfg_attr(blood, blood::visible)]
pub fn beside_perhaps(text: &str) -> Option<(&str, Vec<String>)> {
    (!text.is_empty()).then(|| beside_text(text))
}

/// One that fails with a borrow next to a list.
#[cfg_attr(blood, blood::visible)]
pub fn beside_failure(text: &str) -> Result<u32, (&str, Vec<String>)> {
    text.parse().map_err(|_| beside_text(text))
}

#[cfg_attr(blood, blood::visible)]
pub fn beside_given(text: &str, mut f: impl FnMut((&str, Vec<String>)) -> u64) -> u64 {
    f(beside_text(text)) + f(beside_text("a b c"))
}

/// An enum that is an object, whose variants have both.
#[cfg_attr(blood, blood::visible)]
pub enum BesideAnswer<'a> {
    Lent(&'a str, Vec<String>),
    Part { part: FieldPart, notes: Vec<String>, more: Option<Vec<String>> },
    Neither,
}

#[cfg_attr(blood, blood::visible)]
pub fn beside_answer(which: u32, text: &str) -> BesideAnswer<'_> {
    match which {
        0 => BesideAnswer::Lent(text.trim(), words(text)),
        1 | 2 => BesideAnswer::Part { part: FieldPart::new(which), notes: words(text), more: (which == 2).then(|| words(text)) },
        _ => BesideAnswer::Neither,
    }
}

/// An object in a tuple that Rust gets.
#[cfg_attr(blood, blood::visible)]
pub fn beside_taken((part, number): (FieldPart, u32), all: (FieldPart, Vec<String>)) -> u32 {
    part.number() + number + all.0.number() + all.1.len() as u32
}

#[cfg_attr(blood, blood::visible)]
pub fn beside_taken_perhaps(one: Option<(FieldPart, u32)>) -> Option<(u32, FieldPart)> {
    one.map(|(part, number)| (number, part))
}

/// The closure gives one.
#[cfg_attr(blood, blood::visible)]
pub fn beside_made(f: impl Fn(u32) -> (FieldPart, String)) -> String {
    let ((one, a), (two, b)) = (f(1), f(2));
    format!("{} {a} {} {b}", one.number(), two.number())
}

/// Ends both on the way out.
#[cfg_attr(blood, blood::visible)]
pub fn beside_taken_fails(one: (FieldPart, u32)) -> Result<FieldPart, String> {
    if one.1 == 0 { Err("none".into()) } else { Ok(one.0) }
}

/// Lends its parts to be changed, next to other things.
#[cfg_attr(blood, blood::visible)]
pub struct BesideShelf {
    name: String,
    first: FieldPart,
    second: FieldPart,
}

/// What is at a place of it.
#[cfg_attr(blood, blood::visible)]
pub enum BesidePlace<'a> {
    Full(&'a mut FieldPart),
    Named { part: &'a mut FieldPart, name: &'a str, words: Vec<String> },
    Empty,
}

impl BesideShelf {
    pub fn new(name: &str, first: u32, second: u32) -> Self {
        BesideShelf { name: name.into(), first: FieldPart::new(first), second: FieldPart::new(second) }
    }
    pub fn numbers(&self) -> (u32, u32) {
        (self.first.number(), self.second.number())
    }
    pub fn first_mut(&mut self) -> (u32, &mut FieldPart) {
        (self.first.number(), &mut self.first)
    }
    /// Two at once, and what is only read.
    pub fn both_mut(&mut self) -> (&mut FieldPart, &str, &mut FieldPart) {
        (&mut self.first, &self.name, &mut self.second)
    }
    pub fn all_mut(&mut self) -> [&mut FieldPart; 2] {
        [&mut self.first, &mut self.second]
    }
    pub fn perhaps_mut(&mut self, is: bool) -> Option<(Option<&mut FieldPart>, Vec<String>)> {
        is.then(|| (Some(&mut self.second), words(&self.name)))
    }
    pub fn at(&mut self, place: u32) -> BesidePlace<'_> {
        match place {
            0 => BesidePlace::Full(&mut self.first),
            1 => BesidePlace::Named { part: &mut self.second, words: words(&self.name), name: &self.name },
            _ => BesidePlace::Empty,
        }
    }
    /// What a closure gets may have such a part, too.
    pub fn each_mut(&mut self, mut f: impl FnMut((u32, &mut FieldPart), Option<(&str, &mut FieldPart)>) -> u32) -> u32 {
        let name = self.name.clone();
        f((1, &mut self.first), None) + f((2, &mut self.first), Some((&name, &mut self.second)))
    }
}

/// A borrow in a tuple that is a parameter: Blood passes each part by itself.
#[cfg_attr(blood, blood::visible)]
pub fn beside_cut<'a>((text, at): (&'a str, usize), (numbers, sum): (&[u64], &mut Vec<u64>)) -> &'a str {
    sum.push(numbers.iter().sum());
    &text[at..]
}

/// An object, what is changed in it, and a value of Blood's.
#[cfg_attr(blood, blood::visible)]
pub fn beside_grow<T>(part: (&mut FieldPart, u8, T), more: (FieldPart, Option<&str>)) -> (T, u32, Option<String>) {
    for _ in 0..part.1 {
        part.0.grow();
    }
    let (other, text) = more;
    (part.2, other.number(), text.map(String::from))
}

/// Keeps what it is given in a tuple.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct BesideNotes<'a>(Vec<(&'a str, u32)>);

impl<'a> BesideNotes<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, note: (&'a str, u32)) {
        self.0.push(note);
    }

    pub fn first(&self) -> Option<(&'a str, u32)> {
        self.0.first().copied()
    }
}
