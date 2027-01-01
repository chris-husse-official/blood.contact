//! `arrayvec` for Blood: a name for each of its types in each capacity that the tests use, and a function for what has no
//! such name.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

use std::collections::HashMap;
use std::fmt::Debug;
use std::ops::Bound;

use borsh::{BorshDeserialize, BorshSerialize};
use serde::{Serialize, de::DeserializeOwned};
use upstream::CapacityError;

pub use std::io::Write;
pub use std::iter::{DoubleEndedIterator, ExactSizeIterator, IntoIterator, Iterator};
pub use zeroize::Zeroize;

/// One end of a range.
#[cfg_attr(blood, blood::expose)]
pub type End = Bound<usize>;

/// The elements of an `ArrayVec`, one after the other, to change them.
#[cfg_attr(blood, blood::expose)]
pub type IterMut<'a, T: PartialEq> = std::slice::IterMut<'a, T>;

/// What an `ArrayVec` of any capacity has besides its methods.
pub trait ByHand: Sized {
    type Item;
    type Drain<'a>
    where
        Self: 'a;

    /// `From<[T; CAP]>`. The list has to have as many as there is room for.
    ///
    /// By hand: conversions.
    fn from_array(array: Vec<Self::Item>) -> Self;
    /// `TryFrom<&[T]>`.
    ///
    /// By hand: conversions.
    fn try_from_slice(slice: &[Self::Item]) -> Result<Self, CapacityError>
    where
        Self::Item: Clone;
    /// `FromIterator`.
    ///
    /// By hand: std-collections.
    fn from_iter(items: Vec<Self::Item>) -> Self;
    /// `Extend`.
    ///
    /// By hand: trait-parameters.
    fn extend(&mut self, items: Vec<Self::Item>);
    /// `drain` with any range.
    ///
    /// By hand: trait-parameters.
    fn drain_range(&mut self, from: Bound<usize>, to: Bound<usize>) -> Self::Drain<'_>;
    /// `into_inner`: the array, or the `ArrayVec` if it has room left.
    ///
    /// By hand: value-in-error.
    fn into_inner_or_self(self) -> (Option<Vec<Self::Item>>, Option<Self>);
    /// That of the slice which an `ArrayVec` is, too.
    ///
    /// By hand: slices-that-change.
    fn iter_mut(&mut self) -> std::slice::IterMut<'_, Self::Item>;
}

impl<T, const CAP: usize> ByHand for upstream::ArrayVec<T, CAP> {
    type Item = T;
    type Drain<'a>
        = upstream::Drain<'a, T, CAP>
    where
        T: 'a;

    fn from_array(array: Vec<T>) -> Self {
        let array: [T; CAP] = array.try_into().ok().expect("as many as there is room for");
        Self::from(array)
    }
    fn try_from_slice(slice: &[T]) -> Result<Self, CapacityError>
    where
        T: Clone,
    {
        slice.try_into()
    }
    fn from_iter(items: Vec<T>) -> Self {
        items.into_iter().collect()
    }
    fn extend(&mut self, items: Vec<T>) {
        Extend::extend(self, items)
    }
    fn drain_range(&mut self, from: Bound<usize>, to: Bound<usize>) -> upstream::Drain<'_, T, CAP> {
        self.drain((from, to))
    }
    fn into_inner_or_self(self) -> (Option<Vec<T>>, Option<Self>) {
        match self.into_inner() {
            Ok(array) => (Some(array.into()), None),
            Err(vec) => (None, Some(vec)),
        }
    }
    fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.as_mut_slice().iter_mut()
    }
}

/// `clone_from`, which a type has with its `Clone`.
///
/// By hand: clone-from.
#[cfg_attr(blood, blood::visible)]
pub fn clone_from<T: PartialEq + Clone>(to: &mut ArrayVec4<T>, from: &ArrayVec4<T>) {
    Clone::clone_from(to, from)
}

macro_rules! vecs {
    ($($capacity:literal $vec:ident $into_iter:ident $drain:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [ByHand, IntoIterator]))]
        pub type $vec<T: PartialEq> = upstream::ArrayVec<T, $capacity>;
        #[cfg_attr(blood, blood::expose(traits = [Iterator, DoubleEndedIterator, ExactSizeIterator]))]
        pub type $into_iter<T: PartialEq> = upstream::IntoIter<T, $capacity>;
        #[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator]))]
        pub type $drain<'a, T: PartialEq> = upstream::Drain<'a, T, $capacity>;
    )*};
}

vecs! {
    0 ArrayVec0 IntoIter0 Drain0
    1 ArrayVec1 IntoIter1 Drain1
    2 ArrayVec2 IntoIter2 Drain2
    3 ArrayVec3 IntoIter3 Drain3
    4 ArrayVec4 IntoIter4 Drain4
    5 ArrayVec5 IntoIter5 Drain5
    7 ArrayVec7 IntoIter7 Drain7
    8 ArrayVec8 IntoIter8 Drain8
    10 ArrayVec10 IntoIter10 Drain10
    16 ArrayVec16 IntoIter16 Drain16
}

#[cfg_attr(blood, blood::expose(methods = [new, push]))]
pub type ArrayVec128<T: PartialEq> = upstream::ArrayVec<T, 128>;
#[cfg_attr(blood, blood::expose(methods = [new_const]))]
pub type ArrayVec1024<T: PartialEq> = upstream::ArrayVec<T, 1024>;
#[cfg_attr(blood, blood::expose(methods = [new, try_push, len]))]
pub type ArrayVec4096<T: PartialEq> = upstream::ArrayVec<T, 4096>;

/// What is there only for some types of elements needs a type of Rust's for them. Slices of `usize` don't cross on wasm32.
#[cfg_attr(blood, blood::expose)]
pub type U64s0 = upstream::ArrayVec<u64, 0>;
#[cfg_attr(blood, blood::expose)]
pub type U64s10 = upstream::ArrayVec<u64, 10>;
#[cfg_attr(blood, blood::expose(traits = [Write]))]
pub type Bytes8 = upstream::ArrayVec<u8, 8>;
#[cfg_attr(blood, blood::expose(traits = [ByHand], methods = [from_array, len, as_slice]))]
pub type Bytes65536 = upstream::ArrayVec<u8, 65536>;
#[cfg_attr(blood, blood::expose(traits = [Formats]))]
pub type U32s0 = upstream::ArrayVec<u32, 0>;
#[cfg_attr(blood, blood::expose(traits = [Formats]))]
pub type U32s2 = upstream::ArrayVec<u32, 2>;
#[cfg_attr(blood, blood::expose(traits = [Formats]))]
pub type U32s3 = upstream::ArrayVec<u32, 3>;

macro_rules! strings {
    ($($capacity:literal $string:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [Zeroize, Formats]))]
        pub type $string = upstream::ArrayString<$capacity>;
    )*};
}

strings! {
    0 ArrayString0
    1 ArrayString1
    2 ArrayString2
    3 ArrayString3
    4 ArrayString4
    6 ArrayString6
    9 ArrayString9
    10 ArrayString10
    8 ArrayString8
    11 ArrayString11
    16 ArrayString16
    1024 ArrayString1024
}

/// By hand: copy-lends.
#[cfg_attr(blood, blood::visible)]
pub fn as_str(string: &ArrayString4) -> String {
    string.as_str().into()
}

/// By hand: clone-from.
#[cfg_attr(blood, blood::visible)]
pub fn string_clone_from(to: &mut ArrayString4, from: &ArrayString4) {
    to.clone_from(from)
}

/// A map whose keys the crate's strings are, asked with a text.
#[cfg_attr(blood, blood::expose(methods = [new, insert]))]
pub type StringMap = HashMap<ArrayString16, i32>;

/// `map[text]`.
///
/// By hand: equivalent.
#[cfg_attr(blood, blood::visible)]
pub fn string_map_at(map: &StringMap, text: &str) -> i32 {
    map[text]
}

/// One of serde's tokens, as `serde_test` has them.
///
/// By hand: crate-serde.
#[cfg_attr(blood, blood::visible)]
pub enum Token {
    Seq { len: Option<usize> },
    SeqEnd,
    U32(u32),
    Str(String),
}

fn tokens(tokens: Vec<Token>) -> Vec<serde_test::Token> {
    let token = |token| match token {
        Token::Seq { len } => serde_test::Token::Seq { len },
        Token::SeqEnd => serde_test::Token::SeqEnd,
        Token::U32(n) => serde_test::Token::U32(n),
        Token::Str(text) => serde_test::Token::Str(text.leak()),
    };
    tokens.into_iter().map(token).collect()
}

/// What the tests do with the formats.
pub trait Formats: Sized {
    /// By hand: borsh.
    fn to_borsh(&self) -> Vec<u8>;
    /// By hand: borsh.
    fn from_borsh(bytes: &[u8]) -> Result<Self, std::io::Error>;
    /// By hand: crate-serde.
    fn assert_tokens(&self, expected: Vec<Token>);
    /// By hand: crate-serde.
    fn assert_de_tokens_error(given: Vec<Token>, error: &str);
}

impl<A> Formats for A
where
    A: BorshSerialize + BorshDeserialize + Serialize + DeserializeOwned + PartialEq + Debug,
{
    fn to_borsh(&self) -> Vec<u8> {
        borsh::to_vec(self).unwrap()
    }
    fn from_borsh(bytes: &[u8]) -> Result<Self, std::io::Error> {
        Self::try_from_slice(bytes)
    }
    fn assert_tokens(&self, expected: Vec<Token>) {
        serde_test::assert_tokens(self, &tokens(expected))
    }
    fn assert_de_tokens_error(given: Vec<Token>, error: &str) {
        serde_test::assert_de_tokens_error::<Self>(&tokens(given), error)
    }
}
