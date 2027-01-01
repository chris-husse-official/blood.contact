//! What a hash function of Rust's gets of a key of Blood's.

use std::hash::{Hash, Hasher};

/// Keeps what it gets.
#[derive(Default)]
struct Recorder(Vec<u8>);

impl Hasher for Recorder {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    fn finish(&self) -> u64 {
        0
    }
}

/// The bytes that a hash function gets of `key`.
#[cfg_attr(blood, blood::visible)]
pub fn hashed_bytes<K: Hash>(key: K) -> Vec<u8> {
    let mut recorder = Recorder::default();
    key.hash(&mut recorder);
    recorder.0
}

/// The same of a `str` and a `u64` of Rust's.
#[cfg_attr(blood, blood::visible)]
pub fn hashed_bytes_of_rust(text: &str, number: u64) -> Vec<u8> {
    let mut recorder = Recorder::default();
    (text, number).hash(&mut recorder);
    recorder.0
}

/// Panics when it gets anything.
struct Refuser;

impl Hasher for Refuser {
    fn write(&mut self, _: &[u8]) {
        std::panic::panic_any(());
    }

    fn finish(&self) -> u64 {
        0
    }
}

/// Whether a panic of the hash function came back.
#[cfg_attr(blood, blood::visible)]
pub fn refused_hash<K: Hash>(key: K) -> bool {
    // Where a panic ends the program, there is none to catch.
    if cfg!(panic = "abort") {
        return true;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| key.hash(&mut Refuser))).is_err()
}
