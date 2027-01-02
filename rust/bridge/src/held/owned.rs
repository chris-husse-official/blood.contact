//! Types that Rust may copy and of which Blood has one owner each, so that they can lend what goes on reading them.

/// Which of 64 places are set, and how many there were to begin with.
#[cfg_attr(blood, blood::visible(one_owner))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HeldMask {
    bytes: [u8; 8],
    span: HeldSpan,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HeldSpan(u8);

impl HeldSpan {
    pub fn get(&self) -> u8 {
        self.0
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct HeldOnes<'a> {
    bytes: &'a [u8; 8],
    at: u32,
}

/// Gives one byte after the other to change.
#[cfg_attr(blood, blood::visible)]
pub struct HeldBytesMut<'a>(std::slice::IterMut<'a, u8>);

impl HeldMask {
    pub fn of(places: &[u32]) -> Self {
        let mut mask = HeldMask { bytes: [0; 8], span: HeldSpan(places.len() as u8) };
        for place in places {
            mask.bytes[*place as usize / 8] |= 1 << (place % 8);
        }
        mask
    }
    pub fn ones(&self) -> HeldOnes<'_> {
        HeldOnes { bytes: &self.bytes, at: 0 }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn bytes_mut(&mut self) -> HeldBytesMut<'_> {
        HeldBytesMut(self.bytes.iter_mut())
    }
    pub fn clear(&mut self) {
        self.bytes = [0; 8];
    }
    pub fn span(&self) -> &HeldSpan {
        &self.span
    }
    pub fn count(self) -> u32 {
        self.bytes.iter().map(|byte| byte.count_ones()).sum()
    }
    pub fn both(self, other: HeldMask) -> HeldMask {
        HeldMask { bytes: std::array::from_fn(|i| self.bytes[i] & other.bytes[i]), ..self }
    }
}

impl Iterator for HeldOnes<'_> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        while self.at < 64 {
            let at = self.at;
            self.at += 1;
            if self.bytes[at as usize / 8] & 1 << (at % 8) != 0 {
                return Some(at);
            }
        }
        None
    }
}

impl HeldBytesMut<'_> {
    /// Sets the next byte, and says what it was.
    pub fn set(&mut self, byte: u8) -> Option<u8> {
        self.0.next().map(|place| std::mem::replace(place, byte))
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn held_masks(n: u32) -> Vec<HeldMask> {
    (0..n).map(|i| HeldMask::of(&[i, i + 8])).collect()
}

/// One of a type that has a name only here, and holds no value of its parameter.
pub struct Lane<T> {
    ids: [u32; 3],
    of: std::marker::PhantomData<fn() -> T>,
}

impl<T> Clone for Lane<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Lane<T> {}

#[cfg_attr(blood, blood::expose(one_owner))]
pub type HeldLane<T> = Lane<T>;

#[cfg_attr(blood, blood::visible)]
pub struct HeldIds<'a>(std::slice::Iter<'a, u32>);

impl<T> Lane<T> {
    pub fn new(from: u32) -> Self {
        Lane { ids: [from, from + 1, from + 2], of: std::marker::PhantomData }
    }
    pub fn ids(&self) -> HeldIds<'_> {
        HeldIds(self.ids.iter())
    }
}

impl Iterator for HeldIds<'_> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        self.0.next().copied()
    }
}
