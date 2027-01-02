//! A trait of Rust's that values of Blood have because the bridge says how: an `impl` for the type that stands for them.

use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Read, Write};

/// As in `borsh`: a format with traits of its own, which has a length before each list.
pub trait Pack {
    const KIND: u8;
    fn pack<W: Write>(&self, to: &mut W) -> io::Result<()>;
}

pub trait Unpack: Sized {
    fn unpack<R: Read>(from: &mut R) -> io::Result<Self>;
}

impl<T: Pack> Pack for Vec<T> {
    const KIND: u8 = T::KIND + 1;
    fn pack<W: Write>(&self, to: &mut W) -> io::Result<()> {
        to.write_all(&[self.len() as u8])?;
        self.iter().try_for_each(|one| one.pack(to))
    }
}

impl<T: Unpack> Unpack for Vec<T> {
    fn unpack<R: Read>(from: &mut R) -> io::Result<Self> {
        let count = length(from)?;
        (0..count).map(|_| T::unpack(from)).collect()
    }
}

impl<A: Pack, B: Pack> Pack for (A, B) {
    const KIND: u8 = A::KIND + B::KIND;
    fn pack<W: Write>(&self, to: &mut W) -> io::Result<()> {
        self.0.pack(to)?;
        self.1.pack(to)
    }
}

fn length(from: &mut impl Read) -> io::Result<u8> {
    let mut length = [0];
    from.read_exact(&mut length)?;
    Ok(length[0])
}

#[cfg(blood)]
impl<const N: usize, const P: usize> Pack for crate::__blood_any::Any<N, P>
where
    Self: Serialize,
{
    const KIND: u8 = 1;
    fn pack<W: Write>(&self, to: &mut W) -> io::Result<()> {
        let text = serde_json::to_vec(self)?;
        to.write_all(&[text.len() as u8])?;
        to.write_all(&text)
    }
}

#[cfg(blood)]
impl<const N: usize, const P: usize> Unpack for crate::__blood_any::Any<N, P>
where
    Self: DeserializeOwned,
{
    fn unpack<R: Read>(from: &mut R) -> io::Result<Self> {
        let mut text = vec![0; length(from)? as usize];
        from.read_exact(&mut text)?;
        Ok(serde_json::from_slice(&text)?)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn pack<T: Pack>(value: &T) -> io::Result<Vec<u8>> {
    let mut all = vec![T::KIND];
    value.pack(&mut all)?;
    Ok(all)
}

/// The values are in a list of Rust's, and beside one of another type.
#[cfg_attr(blood, blood::visible)]
pub fn pack_all<T: Pack, U: Pack>(values: Vec<T>, last: U) -> io::Result<Vec<u8>> {
    pack(&(values, last))
}

#[cfg_attr(blood, blood::visible)]
pub fn unpack<T: Unpack>(data: &[u8]) -> io::Result<T> {
    let (_, mut data) = data.split_at_checked(1).ok_or(io::ErrorKind::UnexpectedEof)?;
    T::unpack(&mut data)
}

#[cfg_attr(blood, blood::visible)]
pub fn unpack_all<T: Unpack>(data: &[u8]) -> io::Result<Vec<T>> {
    unpack(data)
}

/// Holds values that Rust packs one by one.
pub struct Crates<T>(Vec<T>);

#[cfg_attr(blood, blood::expose)]
pub type CratesOf<T: Pack> = Crates<T>;

impl<T: Pack> Crates<T> {
    pub fn new() -> Self {
        Crates(Vec::new())
    }
    pub fn load(&mut self, value: T) {
        self.0.push(value);
    }
    pub fn pack(&self) -> io::Result<Vec<u8>> {
        pack(&self.0)
    }
}

/// Which of two says so: a trait whose methods all come from what Blood's values have, for those that are copied as well.
pub trait Louder {
    fn louder(self, other: Self) -> Self;
}

#[cfg(blood)]
impl<const N: usize, const P: usize> Louder for crate::__blood_any::Any<N, P>
where
    Self: Ord,
{
    fn louder(self, other: Self) -> Self {
        self.max(other)
    }
}

#[cfg(blood)]
impl<const N: usize, const P: usize> Louder for crate::__blood_any::Bits<N, P>
where
    Self: Ord,
{
    fn louder(self, other: Self) -> Self {
        self.max(other)
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn loudest<T: Louder>(first: T, second: T) -> T {
    first.louder(second)
}

#[cfg_attr(blood, blood::visible)]
pub fn loudest_twice<T: Louder + Copy>(first: T, second: T) -> (T, T) {
    (first.louder(second), second.louder(first))
}
