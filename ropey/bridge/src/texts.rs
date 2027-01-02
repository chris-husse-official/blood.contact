//! What the tests of the crate have besides the crate: the texts in its `tests/`, and a hasher.

use std::hash::Hasher;

/// `tests/test_text.txt` of the crate.
#[cfg_attr(blood, blood::visible)]
pub const TEST_TEXT: &str = include_str!("../testdata/test_text.txt");

/// `tests/medium.txt` of the crate.
#[cfg_attr(blood, blood::visible)]
pub const MEDIUM: &str = include_str!("../testdata/medium.txt");

/// `tests/small_ascii.txt` of the crate.
#[cfg_attr(blood, blood::visible)]
pub const SMALL_ASCII: &str = include_str!("../testdata/small_ascii.txt");

/// `tests/non_ascii.txt` of the crate.
#[cfg_attr(blood, blood::visible)]
pub const NON_ASCII: &str = include_str!("../testdata/non_ascii.txt");

/// `TEXT` in `tests/proptest_tests.rs`.
#[cfg_attr(blood, blood::visible)]
pub const LONG_GRAPHEMES: &str = include_str!("../testdata/long_graphemes.txt");

/// `ropey::MAX_BYTES`, the greatest length of a chunk.
#[cfg_attr(blood, blood::expose)]
pub use upstream::MAX_BYTES;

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
