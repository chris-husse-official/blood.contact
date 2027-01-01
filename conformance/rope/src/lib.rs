//! Exposes `ropey`: a type that is changed in place, and types that borrow from it. `RopeSlice` is `Copy`, `Bytes`
//! is not, and neither are the iterators over lines and chunks. The functions wrap what is generic.

#[cfg_attr(blood, blood::expose(methods = [from_str, insert, len_chars, len_lines, bytes, chars, lines, chunks, char]))]
pub use ropey::Rope;

#[cfg_attr(blood, blood::expose(methods = [len_chars, get_line, as_str, chunks]))]
pub use ropey::RopeSlice;

#[cfg_attr(blood, blood::expose(methods = []))]
pub use ropey::iter::Bytes;

#[cfg_attr(blood, blood::expose(methods = [next, prev, reversed]))]
pub use ropey::iter::Chars;

#[cfg_attr(blood, blood::expose(methods = [next, prev, reversed]))]
pub use ropey::iter::Lines;

#[cfg_attr(blood, blood::expose(methods = [next, duplicate]))]
pub use ropey::iter::Chunks;

/// The range `start..end` is not one of a text of `len` characters.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub struct BadRange {
    pub start: usize,
    pub end: usize,
    pub len: usize,
}

#[cfg_attr(blood, blood::visible)]
pub fn slice(rope: &Rope, start: usize, end: usize) -> Result<RopeSlice<'_>, BadRange> {
    rope.get_slice(start..end).ok_or(BadRange { start, end, len: rope.len_chars() })
}

#[cfg_attr(blood, blood::visible)]
pub fn remove(rope: &mut Rope, start: usize, end: usize) -> Result<(), BadRange> {
    rope.try_remove(start..end).map_err(|_| BadRange { start, end, len: rope.len_chars() })
}

#[cfg_attr(blood, blood::visible)]
pub fn text(rope: &Rope) -> String {
    rope.to_string()
}

#[cfg_attr(blood, blood::visible)]
pub fn slice_text(slice: RopeSlice<'_>) -> String {
    slice.to_string()
}

#[cfg_attr(blood, blood::visible)]
pub fn next_byte(bytes: &mut Bytes<'_>) -> Option<u8> {
    bytes.next()
}

/// Puts the next `len` bytes of the inserted text in place of the characters `start..end`.
#[cfg_attr(blood, blood::visible)]
#[repr(C)]
pub struct Edit {
    pub start: u64,
    pub end: u64,
    pub len: u64,
}

/// The text after all `edits`, made by a rope that never leaves Rust.
#[cfg_attr(blood, blood::visible)]
pub fn oracle_edit(text: &str, edits: &[Edit], mut inserted: &str) -> String {
    let mut rope = Rope::from_str(text);
    for edit in edits {
        let (now, rest) = inserted.split_at(edit.len as usize);
        rope.remove(edit.start as usize..edit.end as usize);
        rope.insert(edit.start as usize, now);
        inserted = rest;
    }
    rope.to_string()
}
