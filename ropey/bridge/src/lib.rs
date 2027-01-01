//! `ropey` for Blood: the types and the functions of the crate by their own names.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

mod texts;

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Bound;

pub use std::iter::ExactSizeIterator;

pub use texts::{max_bytes, test_file};

/// One end of a range.
#[cfg_attr(blood, blood::expose)]
pub type End = Bound<usize>;

/// What a `Rope` and a `RopeSlice` have besides their methods.
pub trait ByHand {
    /// `self == text`, and that `text == self` is the same.
    ///
    /// By hand: operators.
    fn eq_text(&self, text: &str) -> bool;
    /// `self == text` for a `String`, and that `text == self` is the same.
    ///
    /// By hand: operators.
    fn eq_string(&self, text: String) -> bool;
    /// `self == text` for a `Cow`, and that `text == self` is the same.
    ///
    /// By hand: operators.
    fn eq_cow(&self, text: Cow<'_, str>) -> bool;
    /// `self == rope`.
    ///
    /// By hand: operators.
    fn eq_rope(&self, rope: &upstream::Rope) -> bool;
    /// `Into<String>`.
    ///
    /// By hand: conversions.
    fn into_string(&self) -> String;
    /// `Into<Cow<str>>`.
    ///
    /// By hand: conversions.
    fn into_cow(&self) -> Cow<'_, str>;
    /// Whether `into_cow` borrows, which Blood does not see in a text.
    ///
    /// By hand: conversions.
    fn into_cow_borrows(&self) -> bool;
    /// `Hash::hash`, with a new hasher of the tests of the crate, and what that gives in the end.
    ///
    /// By hand: trait-parameters.
    fn hash_test(&self) -> u64;
}

/// The parts of a `Rope`.
pub trait Parts {
    type Part<'a>
    where
        Self: 'a;

    /// `slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Self::Part<'_>;
    /// `byte_slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Self::Part<'_>;
    /// `get_slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn get_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<Self::Part<'_>>;
    /// `get_byte_slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn get_byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<Self::Part<'_>>;
}

/// The parts of a `RopeSlice`, which borrow from the `Rope`.
pub trait PartsOfSlice {
    type Part;

    /// `slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Self::Part;
    /// `byte_slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Self::Part;
    /// `get_slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn get_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<Self::Part>;
    /// `get_byte_slice` with any range.
    ///
    /// By hand: trait-parameters.
    fn get_byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<Self::Part>;
}

/// What only a `Rope` has.
pub trait Whole: Sized {
    /// `remove` with any range.
    ///
    /// By hand: trait-parameters.
    fn remove_range(&mut self, from: Bound<usize>, to: Bound<usize>);
    /// `try_remove` with any range.
    ///
    /// By hand: trait-parameters.
    fn try_remove_range(&mut self, from: Bound<usize>, to: Bound<usize>) -> Result<(), upstream::Error>;
    /// `from_reader`. The reader has these bytes.
    ///
    /// By hand: trait-parameters.
    fn from_reader_of(bytes: &[u8]) -> std::io::Result<Self>;
    /// `write_to`, into a list.
    ///
    /// By hand: trait-parameters.
    fn write_to_list(&self) -> Vec<u8>;
    /// `From<RopeSlice>`.
    ///
    /// By hand: conversions.
    fn from_slice(slice: upstream::RopeSlice<'_>) -> Self;
    /// `FromIterator<&str>`, with the chunks of a rope.
    ///
    /// By hand: trait-parameters.
    fn from_iter_chunks(chunks: upstream::iter::Chunks<'_>) -> Self;
    /// `Hash::hash_slice` for a list of two ropes, which are `self` and `other`, and what the hasher of a `HashMap` gives.
    ///
    /// By hand: trait-parameters.
    fn hash_slice_with(&self, other: &Self) -> u64;
}

fn range(from: Bound<usize>, to: Bound<usize>) -> (Bound<usize>, Bound<usize>) {
    (from, to)
}

macro_rules! by_hand {
    ($type:ty) => {
        impl ByHand for $type {
            fn eq_text(&self, text: &str) -> bool {
                same(*self == text, text == *self)
            }
            fn eq_string(&self, text: String) -> bool {
                same(*self == text, text == *self)
            }
            fn eq_cow(&self, text: Cow<'_, str>) -> bool {
                same(*self == text, text == *self)
            }
            fn eq_rope(&self, rope: &upstream::Rope) -> bool {
                same(*self == *rope, *rope == *self)
            }
            fn into_string(&self) -> String {
                self.clone().into()
            }
            fn into_cow(&self) -> Cow<'_, str> {
                cow(self)
            }
            fn into_cow_borrows(&self) -> bool {
                matches!(cow(self), Cow::Borrowed(_))
            }
            fn hash_test(&self) -> u64 {
                let mut hasher = texts::TestHasher::default();
                self.hash(&mut hasher);
                hasher.finish()
            }
        }
    };
}
by_hand!(upstream::Rope);
by_hand!(upstream::RopeSlice<'_>);

impl Parts for upstream::Rope {
    type Part<'a> = upstream::RopeSlice<'a>;

    fn slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> upstream::RopeSlice<'_> {
        self.slice(range(from, to))
    }
    fn byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> upstream::RopeSlice<'_> {
        self.byte_slice(range(from, to))
    }
    fn get_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<upstream::RopeSlice<'_>> {
        self.get_slice(range(from, to))
    }
    fn get_byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<upstream::RopeSlice<'_>> {
        self.get_byte_slice(range(from, to))
    }
}

impl<'r> PartsOfSlice for upstream::RopeSlice<'r> {
    type Part = upstream::RopeSlice<'r>;

    fn slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> upstream::RopeSlice<'r> {
        self.slice(range(from, to))
    }
    fn byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> upstream::RopeSlice<'r> {
        self.byte_slice(range(from, to))
    }
    fn get_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<upstream::RopeSlice<'r>> {
        self.get_slice(range(from, to))
    }
    fn get_byte_slice_range(&self, from: Bound<usize>, to: Bound<usize>) -> Option<upstream::RopeSlice<'r>> {
        self.get_byte_slice(range(from, to))
    }
}

/// `==` from both sides.
fn same(one: bool, other: bool) -> bool {
    assert_eq!(one, other, "`a == b` is not `b == a`");
    one
}

/// The conversion of either type: a `RopeSlice` is converted by value, and a `Rope` by reference.
trait ToCow {
    fn to_cow(&self) -> Cow<'_, str>;
}
impl ToCow for upstream::Rope {
    fn to_cow(&self) -> Cow<'_, str> {
        self.into()
    }
}
impl ToCow for upstream::RopeSlice<'_> {
    fn to_cow(&self) -> Cow<'_, str> {
        (*self).into()
    }
}
fn cow(from: &impl ToCow) -> Cow<'_, str> {
    from.to_cow()
}

impl Whole for upstream::Rope {
    fn remove_range(&mut self, from: Bound<usize>, to: Bound<usize>) {
        self.remove(range(from, to));
    }
    fn try_remove_range(&mut self, from: Bound<usize>, to: Bound<usize>) -> Result<(), upstream::Error> {
        self.try_remove(range(from, to))
    }
    fn from_reader_of(bytes: &[u8]) -> std::io::Result<Self> {
        Self::from_reader(bytes)
    }
    fn write_to_list(&self) -> Vec<u8> {
        let mut list = Vec::new();
        self.write_to(&mut list).expect("a list takes everything");
        list
    }
    fn from_slice(slice: upstream::RopeSlice<'_>) -> Self {
        slice.into()
    }
    fn from_iter_chunks(chunks: upstream::iter::Chunks<'_>) -> Self {
        Self::from_iter(chunks)
    }
    fn hash_slice_with(&self, other: &Self) -> u64 {
        let mut hasher = DefaultHasher::new();
        Self::hash_slice(&[self.clone(), other.clone()], &mut hasher);
        hasher.finish()
    }
}

/// What the crate has for its own tests, and hides from its documentation.
pub trait Checked {
    /// `assert_integrity`.
    ///
    /// By hand: hidden.
    fn assert_integrity_of_tree(&self);
    /// `assert_invariants`.
    ///
    /// By hand: hidden.
    fn assert_invariants_of_tree(&self);
}
impl Checked for upstream::Rope {
    fn assert_integrity_of_tree(&self) {
        self.assert_integrity();
    }
    fn assert_invariants_of_tree(&self) {
        self.assert_invariants();
    }
}

/// What the crate has for its own tests, and hides from its documentation.
pub trait Chunked {
    /// `_append_chunk`.
    ///
    /// By hand: hidden.
    fn append_chunk(&mut self, contents: &str);
    /// `_finish_no_fix`.
    ///
    /// By hand: hidden.
    fn finish_no_fix(self) -> upstream::Rope;
}
impl Chunked for upstream::RopeBuilder {
    fn append_chunk(&mut self, contents: &str) {
        self._append_chunk(contents);
    }
    fn finish_no_fix(self) -> upstream::Rope {
        self._finish_no_fix()
    }
}

/// What the crate has for its own tests, and hides from its documentation.
pub trait FromText {
    type Made<'a>;

    /// `from_str_pt`.
    ///
    /// By hand: hidden.
    fn text_from_str_pt(text: &str) -> Self::Made<'_>;
}
impl FromText for upstream::iter::Lines<'_> {
    type Made<'a> = upstream::iter::Lines<'a>;

    fn text_from_str_pt(text: &str) -> upstream::iter::Lines<'_> {
        upstream::iter::Lines::from_str_pt(text)
    }
}

#[cfg_attr(blood, blood::expose(traits = [ByHand, Parts, Whole, Checked]))]
pub use upstream::Rope;
#[cfg_attr(blood, blood::expose(traits = [Chunked]))]
pub use upstream::RopeBuilder;
#[cfg_attr(blood, blood::expose(traits = [ByHand, PartsOfSlice]))]
pub use upstream::RopeSlice;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::iter::Bytes;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub use upstream::iter::Chars;
#[cfg_attr(blood, blood::expose)]
pub use upstream::iter::Chunks;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator, FromText]))]
pub use upstream::iter::Lines;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::byte_to_char_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::byte_to_line_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::char_to_byte_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::char_to_line_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::line_to_byte_idx;
#[cfg_attr(blood, blood::expose)]
pub use upstream::str_utils::line_to_char_idx;
