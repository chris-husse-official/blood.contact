//! Traits that types of std have with one of the crate: Blood has them as functions of the crate's type.

pub use std::cmp::PartialEq;
pub use std::convert::From;
pub use std::ops::{BitOrAssign, Mul};
use std::borrow::Cow;

pub struct Rod<T>(Vec<T>);

#[blood::expose(traits = [From, PartialEq, Mul, BitOrAssign])]
pub type ForStdRod = Rod<u8>;

#[blood::expose(traits = [From])]
pub type ForStdAny<T> = Rod<T>;

impl<T> Rod<T> {
    pub fn new() -> Self {
        Rod(Vec::new())
    }

    pub fn put(&mut self, one: T) {
        self.0.push(one);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl Rod<u8> {
    fn text(&self) -> String {
        self.0.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("-")
    }
}

impl From<Rod<u8>> for String {
    fn from(rod: Rod<u8>) -> String {
        rod.text()
    }
}

impl<'a> From<&'a Rod<u8>> for Cow<'a, str> {
    fn from(rod: &'a Rod<u8>) -> Self {
        Cow::Borrowed(std::str::from_utf8(&rod.0).unwrap_or("none"))
    }
}

/// For a list of the values, whatever they are.
impl<T> From<Rod<T>> for Vec<T> {
    fn from(rod: Rod<T>) -> Vec<T> {
        rod.0
    }
}

impl PartialEq<Rod<u8>> for str {
    fn eq(&self, rod: &Rod<u8>) -> bool {
        self == rod.text()
    }
}

impl PartialEq<Rod<u8>> for &str {
    fn eq(&self, rod: &Rod<u8>) -> bool {
        **self == rod.text()
    }
}

impl PartialEq<Rod<u8>> for String {
    fn eq(&self, rod: &Rod<u8>) -> bool {
        **self == rod.text()
    }
}

/// `2 * rod`
impl Mul<Rod<u8>> for u8 {
    type Output = Rod<u8>;

    fn mul(self, rod: Rod<u8>) -> Rod<u8> {
        Rod(rod.0.into_iter().map(|n| n * self).collect())
    }
}

/// `text |= &rod`
impl BitOrAssign<&Rod<u8>> for String {
    fn bitor_assign(&mut self, rod: &Rod<u8>) {
        self.push_str(&rod.text());
    }
}

/// Two types of one struct, which can be compared all the same.
pub struct Coil<T, S>(Vec<T>, S);

pub struct Left;

pub struct Right;

#[blood::expose(traits = [PartialEq], with = [eq(other = ForStdRight)])]
pub type ForStdLeft<T: PartialEq> = Coil<T, Left>;

#[blood::expose(traits = [PartialEq], with = [eq(Rhs = ForStdLeft)])]
pub type ForStdRight<T: PartialEq> = Coil<T, Right>;

impl<T> Coil<T, Left> {
    pub fn new(all: Vec<T>) -> Self {
        Coil(all, Left)
    }
}

impl<T> Coil<T, Right> {
    pub fn new(all: Vec<T>) -> Self {
        Coil(all, Right)
    }
}

impl<T: PartialEq, S, S2> PartialEq<Coil<T, S2>> for Coil<T, S> {
    fn eq(&self, other: &Coil<T, S2>) -> bool {
        self.0 == other.0
    }
}
