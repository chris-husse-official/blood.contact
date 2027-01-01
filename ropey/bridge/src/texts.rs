//! What the tests of the crate have besides the crate: the texts in its `tests/`, and a hasher.

use std::hash::Hasher;

/// A text in `testdata/`: one of those in the `tests/` of the crate, or `long_graphemes.txt`, which is `TEXT` in
/// `tests/proptest_tests.rs`.
///
/// By hand: hidden.
#[cfg_attr(blood, blood::visible)]
pub fn test_file(name: &str) -> &'static str {
    match name {
        "test_text.txt" => include_str!("../testdata/test_text.txt"),
        "medium.txt" => include_str!("../testdata/medium.txt"),
        "small_ascii.txt" => include_str!("../testdata/small_ascii.txt"),
        "non_ascii.txt" => include_str!("../testdata/non_ascii.txt"),
        "long_graphemes.txt" => include_str!("../testdata/long_graphemes.txt"),
        _ => panic!("no text {name}"),
    }
}

/// `ropey::MAX_BYTES`, the greatest length of a chunk.
///
/// By hand: hidden.
#[cfg_attr(blood, blood::visible)]
pub fn max_bytes() -> usize {
    upstream::MAX_BYTES
}

/// The hasher in `tests/hash.rs`: a default one that gets one more byte after each `write`, so that two `write` are not the
/// same as one with the bytes of both.
#[derive(Default)]
pub(crate) struct TestHasher(std::collections::hash_map::DefaultHasher);

impl Hasher for TestHasher {
    fn finish(&self) -> u64 {
        self.0.finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
        self.0.write_u8(0xFF);
    }
}
