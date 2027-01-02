//! A `&mut` of data that may be absent, and one of a text or of a list, in which Rust changes what is there and adds nothing.

use super::changed::{ChangedBits, ChangedNote, ChangedPoint, ChangedState};

/// Says of each whether it was there.
#[cfg_attr(blood, blood::visible)]
pub fn changed_if(count: Option<&mut u64>, text: Option<&mut String>, note: Option<&mut ChangedNote>) -> (bool, bool, bool) {
    let found = (count.is_some(), text.is_some(), note.is_some());
    if let Some(text) = text {
        text.push('!');
        if let Some(count) = count {
            *count += text.len() as u64;
        }
    }
    if let Some(note) = note {
        note.lines.insert(0, "first".into());
    }
    found
}

/// More words than a call has parameters for, a list of numbers, and bytes of an object that is `Copy`.
#[cfg_attr(blood, blood::visible)]
pub fn changed_if_wide(parts: Option<&mut [u16; 6]>, list: Option<&mut Vec<u32>>, bits: Option<&mut ChangedBits>) -> usize {
    let mut done = 0;
    if let Some(parts) = parts {
        parts.reverse();
        done += 1;
    }
    if let Some(list) = list {
        list.push(7);
        done += 10;
    }
    if let Some(bits) = bits {
        *bits = ChangedBits::new(bits.bits() + 1);
        done += 100;
    }
    done
}

impl ChangedPoint {
    /// Beside a `self` that Rust changes.
    pub fn take_from(&mut self, other: Option<&mut ChangedPoint>) -> bool {
        other.map(|other| std::mem::swap(self, other)).is_some()
    }
}

/// Also if the call fails.
#[cfg_attr(blood, blood::visible)]
pub fn changed_if_fails(text: Option<&mut String>, fails: bool) -> Result<usize, String> {
    let Some(text) = text else { return Ok(0) };
    text.insert(0, '>');
    if fails { Err(text.clone()) } else { Ok(text.len()) }
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_letters(text: &mut str) -> usize {
    text.make_ascii_uppercase();
    text.len()
}

/// Numbers that are a `char` or have parts in Rust, values that may be absent, and data.
#[cfg_attr(blood, blood::visible)]
pub fn changed_all(letters: &mut [char], pairs: &mut [(u8, bool)], maybe: &mut [Option<u16>]) -> usize {
    letters.reverse();
    for (number, is_odd) in pairs.iter_mut() {
        *number += 1;
        *is_odd = *number % 2 == 1;
    }
    for one in maybe.iter_mut() {
        *one = match one {
            Some(_) => None,
            None => Some(5),
        };
    }
    letters.len() + pairs.len() + maybe.len()
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_all_data(names: &mut [String], states: &mut [ChangedState], bits: &mut [ChangedBits]) {
    names.sort();
    states.fill_with(|| ChangedState::Idle);
    bits.reverse();
}

/// A text and a list that may be absent.
#[cfg_attr(blood, blood::visible)]
pub fn changed_all_if(text: Option<&mut str>, names: Option<&mut [String]>) -> usize {
    let mut done = 0;
    if let Some(text) = text {
        text.make_ascii_uppercase();
        done += 1;
    }
    if let Some(names) = names {
        names.reverse();
        done += 10;
    }
    done
}

/// A slice whose elements Blood has in another layout.
#[cfg_attr(blood, blood::visible)]
pub fn some_of(all: &[Option<u8>]) -> u32 {
    all.iter().flatten().map(|n| u32::from(*n)).sum()
}
