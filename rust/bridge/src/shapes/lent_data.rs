//! Data behind a `&`: a result that stays in Rust, of which Blood gets a copy, and an argument that may be absent.

use super::changed::ChangedBits;
use std::collections::BTreeMap;

// Neither is `Clone`, as a copy for Blood needs no clone.
#[cfg_attr(blood, blood::visible)]
pub enum LentKind {
    Small,
    Wide(u32),
    Other { text: String },
}

#[cfg_attr(blood, blood::visible)]
pub struct LentNote {
    pub title: String,
    pub kinds: Vec<LentKind>,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq)]
pub enum LentMark {
    Low,
    High,
}

/// One whose fields have no place that both languages agree on.
#[cfg_attr(blood, blood::visible)]
pub struct LentPair {
    pub mark: LentMark,
    pub at: u64,
}

#[cfg_attr(blood, blood::visible)]
pub struct LentBook {
    notes: Vec<LentNote>,
    names: Vec<String>,
    marks: Vec<LentMark>,
    index: BTreeMap<String, LentNote>,
    bits: Vec<ChangedBits>,
}

fn note(n: usize) -> LentNote {
    let kinds = vec![LentKind::Small, LentKind::Wide(n as u32), LentKind::Other { text: format!("kind {n}") }];
    LentNote { title: format!("note {n}"), kinds }
}

impl LentBook {
    pub fn new(len: usize) -> LentBook {
        LentBook {
            notes: (0..len).map(note).collect(),
            names: (0..len).map(|n| format!("name {n}")).collect(),
            marks: (0..len).map(|n| if n % 2 == 0 { LentMark::Low } else { LentMark::High }).collect(),
            bits: (0..len).map(|n| ChangedBits::new(n as u32)).collect(),
            index: (0..len).map(|n| (format!("name {n}"), note(n))).collect(),
        }
    }

    pub fn first(&self) -> &LentNote {
        &self.notes[0]
    }

    pub fn note(&self, i: usize) -> Option<&LentNote> {
        self.notes.get(i)
    }

    pub fn named(&self, name: &str) -> Result<&LentNote, String> {
        self.index.get(name).ok_or_else(|| format!("no {name}"))
    }

    pub fn beside(&self, i: usize) -> (u8, &LentNote, &str) {
        (7, &self.notes[i], &self.names[i])
    }

    pub fn all(&self) -> &[LentNote] {
        &self.notes
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn marks(&self) -> Option<&[LentMark]> {
        (!self.marks.is_empty()).then_some(&self.marks)
    }

    pub fn index(&self) -> &BTreeMap<String, LentNote> {
        &self.index
    }

    /// Objects of which Blood has the bytes are data as well.
    pub fn bits(&self) -> Option<&[ChangedBits]> {
        Some(&self.bits)
    }

    /// A closure of Blood's gets a copy, too.
    pub fn each(&self, mut to: impl FnMut(&LentNote, Option<&[String]>)) {
        for (i, note) in self.notes.iter().enumerate() {
            to(note, (i > 0).then_some(&self.names[..i]));
        }
    }

    /// What is pushed has no effect on what Blood has read before.
    pub fn push(&mut self, note: LentNote) {
        self.notes.push(note);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn lent_more_kinds<'a>(a: &'a LentNote, b: &'a LentNote) -> &'a LentNote {
    if a.kinds.len() >= b.kinds.len() { a } else { b }
}

#[cfg_attr(blood, blood::visible)]
pub fn lent_high(marks: &[LentMark]) -> usize {
    marks.iter().filter(|mark| **mark == LentMark::High).count()
}

#[cfg_attr(blood, blood::visible)]
pub fn lent_pairs(pairs: &[LentPair], parts: &[(u8, bool)], maybe: &[Option<u16>]) -> u64 {
    let high: u64 = pairs.iter().filter(|pair| pair.mark == LentMark::High).map(|pair| pair.at).sum();
    let parts: u64 = parts.iter().filter(|part| part.1).map(|part| part.0 as u64).sum();
    high + parts + maybe.iter().flatten().map(|n| *n as u64).sum::<u64>()
}

/// Each of them may be absent.
#[cfg_attr(blood, blood::visible)]
pub fn lent_if(
    note: Option<&LentNote>,
    marks: Option<&[LentMark]>,
    names: Option<&[String]>,
    pair: Option<&LentPair>,
    number: Option<&f64>,
) -> String {
    format!(
        "{} {} {} {} {}",
        note.map_or("-", |note| &note.title),
        marks.map_or(0, lent_high),
        names.map_or("-".into(), |names| names.join("+")),
        pair.map_or(0, |pair| pair.at),
        number.unwrap_or(&0.5)
    )
}
