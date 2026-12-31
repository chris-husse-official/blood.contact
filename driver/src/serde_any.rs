// What `serde` does with a value of Blood that Rust keeps, `Any` of `erased.rs`: this gives it `Serialize` and
// `Deserialize`. Like `serde_bridge.rs` this file is no part of the driver, `wrappers.rs` puts it into the crate.
//
// The function that comes with each value knows its type. It says what serde sees of the value, as words and a text,
// and makes one from such words. The other side is `std/rust/any_serde.blood` of Blood.
//
// `Deserialize` has no value that could bring the function. So the wrapper of a function that may read one says which
// it is, for as long as the call lasts: see [`expect`]. The driver refuses each function that could give Rust something
// to make such a value with at another time.

use super::rt;
use super::serde::de::{Deserialize, Deserializer, Error};
use super::serde::ser::{Serialize, Serializer};
use super::serde_bridge::{self, Blood, Shape};
use crate::__blood_any::{Any, ask};
use rt::cell::Cell;
use rt::marker::PhantomData;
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

/// The description of the type that `glue` is for.
///
/// # Safety
/// See [`Sent::ask`].
unsafe fn shape(glue: u64, low: u64, high: u64) -> &'static Shape {
    let mut handle = serde_bridge::known(low, high);
    if handle == 0 {
        let sent = unsafe { Sent::ask(glue, DESCRIBE, 0) };
        handle = serde_bridge::describe(low, high, sent.words(), sent.text());
    }
    unsafe { serde_bridge::shape(handle) }
}

impl<const N: usize, const P: usize> Serialize for Any<N, P> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let glue = self.glue();
        let sent = unsafe { Sent::ask(glue, WRITE, self.address()) };
        let shape = unsafe { shape(glue, sent.room[1], sent.room[2]) };
        Blood::<0>::lent(shape, sent.words(), sent.text()).serialize(s)
    }
}

/// How a value for one type parameter is made.
#[derive(Clone, Copy)]
struct Making {
    glue: u64,
    /// The words that a value has in place.
    size: usize,
    /// Of the type, once it has been needed.
    shape: Option<&'static Shape>,
}

rt::thread_local! {
    /// For each type parameter of the running function that may be read.
    static MAKING: [Cell<Option<Making>>; 8] = const { [const { Cell::new(None) }; 8] };
}

/// Until this is dropped, an `Any<N, P>` that is deserialized on this thread is of the type that the glue is for.
pub struct Expected<const P: usize> {
    before: Option<Making>,
    /// Not `Send`: it belongs to its thread.
    _thread: PhantomData<*const ()>,
}

/// # Safety
/// `glue` is a function of Blood for the type of which each `Any<N, P>` in the call is, and it knows how to read one.
#[inline]
pub unsafe fn expect<const N: usize, const P: usize>(glue: u64) -> Expected<P> {
    expected(Some(Making { glue, size: N, shape: None }))
}

/// Until this is dropped, none can be made: for a value that is dropped while another function runs.
#[inline]
pub fn expect_none<const P: usize>() -> Expected<P> {
    expected(None)
}

#[inline]
fn expected<const P: usize>(making: Option<Making>) -> Expected<P> {
    // A value can be dropped when its thread has ended already. Then nothing is read any more, either.
    let before = MAKING.try_with(|all| all[P].replace(making)).unwrap_or(None);
    Expected { before, _thread: PhantomData }
}

impl<const P: usize> Drop for Expected<P> {
    #[inline]
    fn drop(&mut self) {
        let _ = MAKING.try_with(|all| all[P].set(self.before));
    }
}

impl<'de, const N: usize, const P: usize> Deserialize<'de> for Any<N, P> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let making = MAKING.with(|all| all[P].get()).filter(|making| making.size == N);
        let Some(mut making) = making else {
            return Err(D::Error::custom(
                "the Rust library makes a Blood value on another thread than the one that called it",
            ));
        };
        let shape = making.shape.unwrap_or_else(|| {
            let mut id = [0; 2];
            unsafe { ask(making.glue, IDENTIFY, 0, id.as_mut_ptr() as usize as u64) };
            let shape = unsafe { shape(making.glue, id[0], id[1]) };
            making.shape = Some(shape);
            MAKING.with(|all| all[P].set(Some(making)));
            shape
        });
        let (words, text) = serde_bridge::read(shape, d)?;
        let ([a, b, c], [d, e, f]) = (super::hand_over(words), super::hand_over(text.into_bytes()));
        let parts = [a, b, c, d, e, f];
        let mut value = [MaybeUninit::<u64>::uninit(); WORDS];
        let to = value.as_mut_ptr() as usize as u64;
        unsafe {
            ask(making.glue, READ, parts.as_ptr() as usize as u64, to);
            Ok(Any::take(making.glue, value.as_ptr().cast()))
        }
    }
}
