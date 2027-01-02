//! Data with a `PhantomData` in it, which is there for rustc alone.

use std::marker::PhantomData;

#[derive(Clone, Copy)]
#[cfg_attr(blood, blood::visible)]
pub struct Metre;

/// A number that says what it counts.
pub struct Count<U> {
    pub number: u32,
    pub unit: PhantomData<U>,
}

#[cfg_attr(blood, blood::expose)]
pub type PhantomMetres = Count<Metre>;
/// Of a type of Blood's.
#[cfg_attr(blood, blood::expose)]
pub type PhantomCount<T> = Count<T>;

#[cfg_attr(blood, blood::visible)]
pub struct PhantomNote {
    pub text: String,
    pub of: (u8, PhantomData<Vec<String>>),
}

#[cfg_attr(blood, blood::visible)]
pub fn phantom_more(a: PhantomMetres, all: &[PhantomMetres], alone: PhantomData<u8>) -> (PhantomMetres, Vec<PhantomMetres>, PhantomData<u8>) {
    let more = |x: &PhantomMetres| Count { number: x.number + 1, unit: PhantomData };
    (more(&a), all.iter().map(more).collect(), alone)
}

#[cfg_attr(blood, blood::visible)]
pub fn phantom_notes(note: &mut PhantomNote, all: Option<Vec<PhantomNote>>) -> Option<Vec<PhantomNote>> {
    note.text.push('!');
    note.of.0 += 1;
    all
}

#[cfg_attr(blood, blood::visible)]
pub fn phantom_closure(f: impl Fn(PhantomData<String>, &PhantomMetres) -> PhantomMetres) -> u32 {
    f(PhantomData, &Count { number: 4, unit: PhantomData }).number
}

#[cfg_attr(blood, blood::visible)]
pub fn phantom_value<T>(value: T, count: PhantomCount<T>) -> (T, PhantomCount<T>) {
    (value, Count { number: count.number * 2, unit: count.unit })
}
