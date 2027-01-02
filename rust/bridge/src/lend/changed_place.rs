//! A `&mut` of data that an object lends, to be read and changed where it is.

use crate::shapes::changed::{ChangedBits, ChangedNote, ChangedPoint, ChangedState};
use crate::waits::Gate;
use std::collections::BTreeMap;

/// Has a part of each kind, and gives none of them away.
#[cfg_attr(blood, blood::visible)]
pub struct Ledger {
    sums: Vec<u64>,
    title: String,
    last: Option<char>,
    at: ChangedPoint,
    state: ChangedState,
    note: ChangedNote,
    bits: ChangedBits,
    names: BTreeMap<String, u64>,
}

impl Ledger {
    pub fn new(title: &str) -> Ledger {
        Ledger {
            sums: vec![1, 2, 3],
            title: title.into(),
            last: Some('a'),
            at: ChangedPoint { x: 1, y: 2.0 },
            state: ChangedState::Idle,
            note: ChangedNote { title: "n".into(), lines: vec!["l".into()] },
            bits: ChangedBits::new(4),
            names: BTreeMap::new(),
        }
    }

    /// What is in it, for a look at what has changed.
    pub fn told(&self) -> String {
        let Ledger { sums, title, last, at, state, note, bits, names } = self;
        format!("{sums:?} {title} {last:?} {} {state:?} {:?} {} {names:?}", at.x, note.lines, bits.bits())
    }

    pub fn first_mut(&mut self) -> &mut u64 {
        &mut self.sums[0]
    }

    /// `None` if there are not so many.
    pub fn sum_mut(&mut self, at: usize) -> Option<&mut u64> {
        self.sums.get_mut(at)
    }

    pub fn sums_mut(&mut self) -> &mut Vec<u64> {
        &mut self.sums
    }

    pub fn title_mut(&mut self) -> &mut String {
        &mut self.title
    }

    pub fn title_if_mut(&mut self, is_open: bool) -> Result<&mut String, String> {
        if is_open { Ok(&mut self.title) } else { Err("closed".into()) }
    }

    /// Two at once, which are apart.
    pub fn both_mut(&mut self) -> (&mut String, &mut u64) {
        (&mut self.title, &mut self.sums[1])
    }

    pub fn last_mut(&mut self) -> &mut Option<char> {
        &mut self.last
    }

    pub fn at_mut(&mut self) -> &mut ChangedPoint {
        &mut self.at
    }

    pub fn state_mut(&mut self) -> &mut ChangedState {
        &mut self.state
    }

    pub fn note_mut(&mut self) -> &mut ChangedNote {
        &mut self.note
    }

    pub fn bits_mut(&mut self) -> &mut ChangedBits {
        &mut self.bits
    }

    pub fn names_mut(&mut self) -> &mut BTreeMap<String, u64> {
        &mut self.names
    }

    pub async fn first_later(&mut self, gate: &Gate) -> &mut u64 {
        gate.pass().await;
        &mut self.sums[0]
    }
}

/// A function that is no method, and the longer of the two titles.
#[cfg_attr(blood, blood::visible)]
pub fn longer_title<'a>(a: &'a mut Ledger, b: &'a mut Ledger) -> &'a mut String {
    if a.title.len() >= b.title.len() { &mut a.title } else { &mut b.title }
}
