// What `serde` does with a value of Blood that Rust keeps, `Any` of `erased.rs`: this gives it `Serialize` and
// `Deserialize`. Like `serde_bridge.rs` this file is no part of the driver, `wrappers.rs` puts it into the crate.
//
// The function that comes with each value knows its type. It says what serde sees of the value, as words and a text,
// and makes one from such words. The other side is `std/rust/any_serde.blood` of Blood.
//
// `Deserialize` has no value that could bring the function: see `Making` in `erased.rs`.

use super::rt;
use super::serde::de::{Deserialize, Deserializer, Error};
use super::serde::ser::{Serialize, Serializer};
use super::serde_bridge::{self, Blood};
use crate::__blood_any::{Any, Bits, ELSEWHERE, ask, making, remember};
use rt::mem::MaybeUninit;
use rt::option::Option::{self, None, Some};
use rt::prelude::v1::*;
use rt::result::Result::{self, Err, Ok};

const WRITE: u64 = 16;
const DESCRIBE: u64 = 17;
const END: u64 = 18;
const READ: u64 = 19;
const IDENTIFY: u64 = 20;

/// The most words of a value.
const WORDS: usize = 8;

/// Words and a text that Blood lends: what ends that, the two words of the type's id, and where the two are.
struct Sent {
    glue: u64,
    room: [u64; 7],
}

impl Sent {
    /// # Safety
    /// `glue` is a function of Blood that knows `serde`, and `value` the address of a value of its type.
    unsafe fn ask(glue: u64, operation: u64, value: u64) -> Sent {
        let mut room = [0; 7];
        unsafe { ask(glue, operation, value, room.as_mut_ptr() as usize as u64) };
        Sent { glue, room }
    }

    fn words(&self) -> &[u64] {
        let [_, _, _, start, len, _, _] = self.room;
        unsafe { super::slice(start as usize as *const u64, len as usize) }
    }

    fn text(&self) -> &str {
        let [_, _, _, _, _, start, len] = self.room;
        unsafe { rt::str::from_utf8_unchecked(super::slice(start as usize as *const u8, len as usize)) }
    }
}

impl Drop for Sent {
    fn drop(&mut self) {
        unsafe { ask(self.glue, END, 0, self.room.as_mut_ptr() as usize as u64) };
    }
}

/// What `serde_bridge` calls the type that `glue` is for.
///
/// # Safety
/// See [`Sent::ask`].
unsafe fn handle(glue: u64, low: u64, high: u64) -> u64 {
    let known = serde_bridge::known(low, high);
    if known != 0 {
        return known;
    }
    let sent = unsafe { Sent::ask(glue, DESCRIBE, 0) };
    serde_bridge::describe(low, high, sent.words(), sent.text())
}

impl<const N: usize, const P: usize> Serialize for Bits<N, P> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let glue = self.glue();
        let sent = unsafe { Sent::ask(glue, WRITE, self.address()) };
        let shape = unsafe { serde_bridge::shape(handle(glue, sent.room[1], sent.room[2])) };
        Blood::<0>::lent(shape, sent.words(), sent.text()).serialize(s)
    }
}

impl<'de, const N: usize, const P: usize> Deserialize<'de> for Bits<N, P> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let Some(mut making) = making::<P>(N, READ) else { return Err(D::Error::custom(ELSEWHERE)) };
        if making.shape == 0 {
            let mut id = [0; 2];
            unsafe { ask(making.glue, IDENTIFY, 0, id.as_mut_ptr() as usize as u64) };
            making.shape = unsafe { handle(making.glue, id[0], id[1]) };
            remember::<P>(making);
        }
        let shape = unsafe { serde_bridge::shape(making.shape) };
        let (words, text) = serde_bridge::read(shape, d)?;
        let ([a, b, c], [d, e, f]) = (super::hand_over(words), super::hand_over(text.into_bytes()));
        let parts = [a, b, c, d, e, f];
        let mut value = [MaybeUninit::<u64>::uninit(); WORDS];
        let to = value.as_mut_ptr() as usize as u64;
        unsafe {
            ask(making.glue, READ, parts.as_ptr() as usize as u64, to);
            Ok(Bits::take(making.glue, value.as_ptr().cast()))
        }
    }
}

impl<const N: usize, const P: usize> Serialize for Any<N, P> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl<'de, const N: usize, const P: usize> Deserialize<'de> for Any<N, P> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Bits::deserialize(d).map(Any)
    }
}
