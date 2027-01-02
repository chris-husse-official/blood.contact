//! Its code in the wrappers, and its part of the view.

use crate::encode::{decode as decode_any, encode as encode_any, put, words as words_of};
use super::{Collection, Rows};
use crate::subset::Shape;
use crate::wrappers::{Argument, in_words};

/// The address of the block, how many rows there are, and the room of the block.
pub const WORDS: usize = 3;

pub fn encode(rows: &Rows, value: &str, at: usize, slots: &mut usize) -> String {
    let Rows { of: row, source } = rows;
    let value = match source {
        Collection::Slice => format!("rt::vec::Vec::from({value})"),
        _ => value.into(),
    };
    let width = words_of(row);
    // The first word of the block is not used, so no word of a row is the `word` of a result.
    let row = encode_any(row, "value", 1, slots);
    format!(
        "{{ let all = {value}; let count = all.len(); let mut rows = rt::vec![0u64; 1 + count * {width}]; \
         for (i, value) in all.into_iter().enumerate() \
         {{ let out = rows.as_mut_ptr().add(i * {width}); {row}}} \
         let parts = hand_over(rows); {}{}{}}} ",
        put(at, "parts[0]"),
        put(at + 1, "count as u64"),
        put(at + 2, "parts[2]"),
    )
}

/// What makes the collection of the list `all`.
fn collected(source: Collection) -> String {
    let (name, arguments) = match source {
        Collection::Vec => return "all".into(),
        Collection::Slice => return "all.into_boxed_slice()".into(),
        Collection::VecDeque => ("VecDeque", "_"),
        Collection::HashSet => ("HashSet", "_, _"),
        Collection::BTreeSet => ("BTreeSet", "_"),
        Collection::HashMap => ("HashMap", "_, _, _"),
        Collection::BTreeMap => ("BTreeMap", "_, _"),
    };
    format!("all.into_iter().collect::<rt::collections::{name}<{arguments}>>()")
}

pub fn decode(rows: &Rows, words: &str, at: usize) -> String {
    let Rows { of: row, source } = rows;
    format!(
        "{{ let (block, count) = ({words}[{at}], {words}[{}] as usize); let mut all = rt::vec::Vec::with_capacity(count); \
         for i in 0..count {{ let words = &*(block as usize as *const [u64; {}]).add(i); all.push({}); }} \
         end_block(block); {} }}",
        at + 1,
        words_of(row),
        decode_any(row, "words", 0),
        collected(*source)
    )
}

/// `shape` is the list.
pub fn argument(a: &str, shape: &Shape) -> Argument {
    let (declared, prepared) = in_words(a, shape);
    Argument { moves: true, ..Argument::new(a, declared, prepared) }
}

/// The type in the view.
pub fn json(row: String) -> String {
    format!(r#"{{"kind": "rows", "of": {row}}}"#)
}
