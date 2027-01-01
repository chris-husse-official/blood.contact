//! `conformance/nested`: data of any size, at the edges that Blood never reaches.

mod common;

use common::*;

#[test]
fn wrong_streams_from_c() {
    let run = run_c("nested", &built("nested").join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// A wrapper of a reference that is a list if what it refers to is one, as crates have it: rustc then looks for a list
/// in a wrapper in a wrapper, without an end, unless the code for maps says which map it means.
#[test]
fn maps_beside_lists_in_wrappers() {
    let dir = fresh_dir("wrapped");
    let source = "
        pub struct Wrap<T>(pub T);
        impl<'a, T> IntoIterator for &'a Wrap<T>
        where
            &'a T: IntoIterator,
        {
            type Item = <&'a T as IntoIterator>::Item;
            type IntoIter = <&'a T as IntoIterator>::IntoIter;
            fn into_iter(self) -> Self::IntoIter {
                (&self.0).into_iter()
            }
        }
        #[cfg_attr(blood, blood::visible)]
        pub fn lengths(words: Vec<String>) -> Vec<(String, u64)> {
            words.into_iter().map(|word| (word.clone(), word.len() as u64)).collect()
        }
    ";
    let out = compile(&dir, "wrapped", &[], source);
    assert!(out.status.success(), "{}", stderr(&out));
}
