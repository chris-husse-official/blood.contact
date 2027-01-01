//! Blood's own types as type arguments of Rust's.
//!
//! Rust compiles a generic type once per argument, and it cannot compile one for a type of Blood. So a
//! `#[blood::expose] pub type Queue<T> = VecDeque<T>` is compiled for a type that stands for any value of Blood:
//! `Any<N, P>` holds the value's own `N` words, whatever they mean, and the address of a function of Blood that
//! knows. Nothing is allocated for it. A larger value is behind a pointer, on Blood's side.
//!
//! For a parameter with the bound `T: Copy` it is a `Bits<N, P>`, which has the same and nothing to drop.
//!
//! `P` is the number of the type parameter. Two parameters are thus two types to Rust, and what it says about a
//! signature with them in it says which parameter stands where.
//!
//! There is one Rust type for all types of Blood, and three things follow from that:
//!
//! - Every value brings the function for its type. It has what the parameter's bounds ask for, so each method only
//!   gets to Blood if the values in the container are known to have what it needs: [`needs`].
//! - Whatever tells types apart at run time would take a value of one type for one of another. [`crate::told_apart`]
//!   sees to it that nothing in the library does.
//! - Blood checks the types that Rust cannot see: `Queue<str>` and `Queue<u64>` are two types there.

use crate::exact;
use crate::generic;
use crate::marks::ExposedType;
use rustc_hir::LangItem;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::traits::BuiltinImplSource;
use rustc_middle::ty::elaborate::elaborate;
use rustc_middle::ty::{
    self, Clause, ClauseKind, GenericArg, GenericArgs, GenericArgsRef, Ty, TyCtxt, Upcast,
};
use rustc_span::{Symbol, sym};
use rustc_trait_selection::traits::{Obligation, ObligationCause, ObligationCtxt};
use std::collections::{BTreeMap, BTreeSet};

/// How many words a value can have in place. Each parameter of a type has a size of its own.
pub const SIZES: [usize; 3] = [1, 3, 8];

/// The words that a value takes where it crosses: Blood makes room for the largest size.
pub const WORDS: usize = 8;

const MODULE: &str = "__blood_any";

/// The type that stands for Blood's, as the first run needs it: what it has, and not how. It has to be fine with
/// whatever the crate forbids. Its fields are the ones of the second run, for the sizes of all types that hold one.
const DECLARED: &str = r#"/// Added for Blood
pub mod __blood_any {
    extern crate std as rt;

    type Glue = unsafe extern "C" fn(operation: u64, a: u64, b: u64, captured: *const ()) -> u64;

    /// Any value of Blood that can be copied bit by bit
    #[repr(C)]
    pub struct Bits<const N: usize, const P: usize> {
        glue: Glue,
        words: [rt::mem::MaybeUninit<u64>; N],
    }

    impl<const N: usize, const P: usize> rt::marker::Copy for Bits<N, P> {}

    impl<const N: usize, const P: usize> rt::clone::Clone for Bits<N, P> {
        fn clone(&self) -> Self {
            *self
        }
    }

    /// Any value of Blood
    #[repr(transparent)]
    pub struct Any<const N: usize, const P: usize>(pub Bits<N, P>);

    impl<const N: usize, const P: usize> rt::ops::Drop for Any<N, P> {
        fn drop(&mut self) {}
    }

    impl<const N: usize, const P: usize> rt::clone::Clone for Any<N, P> {
        fn clone(&self) -> Self {
            Any(self.0)
        }
    }
@BOTH@}"#;

/// What both types of [`DECLARED`] have.
const DECLARED_FOR_BOTH: &str = r#"
    impl<const N: usize, const P: usize> rt::cmp::PartialEq for @NAME@<N, P> {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::Eq for @NAME@<N, P> {}

    impl<const N: usize, const P: usize> rt::cmp::Ord for @NAME@<N, P> {
        fn cmp(&self, _: &Self) -> rt::cmp::Ordering {
            rt::cmp::Ordering::Equal
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialOrd for @NAME@<N, P> {
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::option::Option::Some(rt::cmp::Ord::cmp(self, other))
        }
    }

    impl<const N: usize, const P: usize> rt::hash::Hash for @NAME@<N, P> {
        fn hash<H: rt::hash::Hasher>(&self, _: &mut H) {}
    }

    impl<const N: usize, const P: usize> rt::fmt::Display for @NAME@<N, P> {
        fn fmt(&self, _: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::result::Result::Ok(())
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Debug for @NAME@<N, P> {
        fn fmt(&self, _: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::result::Result::Ok(())
        }
    }

    impl<const N: usize, const P: usize> rt::default::Default for @NAME@<N, P> {
        fn default() -> Self {
            rt::unimplemented!()
        }
    }
"#;

/// What [`DECLARED`] has as well if the crate uses serde itself, by the name [`crate::wrappers::SERDE`].
const DECLARED_FOR_SERDE: &str = r#"
    impl<const N: usize, const P: usize> serde::Serialize for @NAME@<N, P> {
        fn serialize<S: serde::Serializer>(&self, _: S) -> rt::result::Result<S::Ok, S::Error> {
            rt::unimplemented!()
        }
    }

    impl<'de, const N: usize, const P: usize> serde::Deserialize<'de> for @NAME@<N, P> {
        fn deserialize<D: serde::Deserializer<'de>>(_: D) -> rt::result::Result<Self, D::Error> {
            rt::unimplemented!()
        }
    }
"#;

/// The module for the first run.
pub fn declared(has_serde: bool) -> String {
    let mut both = String::new();
    if has_serde {
        both += "\n    extern crate __blood_serde as serde;\n";
    }
    for name in ["Any", "Bits"] {
        both += &DECLARED_FOR_BOTH.replace("@NAME@", name);
        if has_serde {
            both += &DECLARED_FOR_SERDE.replace("@NAME@", name).replace("serde::", "self::serde::");
        }
    }
    DECLARED.replace("@BOTH@", &both)
}

/// The same for the second run.
pub const SOURCE: &str = r#"mod __blood_any {
    extern crate std as rt;

    use self::rt::mem::{ManuallyDrop, MaybeUninit};

    /// A function of Blood: the number of the operation, and the addresses of one or two values. Blood's calling
    /// convention has a last parameter for what a closure captures. This one captures nothing.
    type Glue = unsafe extern "C" fn(operation: u64, a: u64, b: u64, captured: *const ()) -> u64;

    const DROP: u64 = 0;
    const CLONE: u64 = 1;
    const EQ: u64 = 2;
    const CMP: u64 = 3;
    const HASH: u64 = 4;
    const END_HASHED: u64 = 5;
    /// What the answer to `HASH` is for a text and for a list. Any other one is a number of words.
    const HASHED_TEXT: u64 = 10;
    const HASHED_LIST: u64 = 11;
    const FILL_LIST: u64 = 6;
    const EMPTY_LIST: u64 = 7;
    const GIVE_LIST: u64 = 8;
    const END_LIST: u64 = 9;
    const SHOW: u64 = 10;
    const END_SHOWN: u64 = 11;
    const MAKE: u64 = 12;
    const PARTIAL_CMP: u64 = 13;

    /// The words of a value of Blood, moved here bit by bit, and the function that knows the value. Some of the bits can be
    /// padding.
    ///
    /// By itself this stands for a type that is `Copy` in Blood, for `T: Copy`: nothing has to end, and a copy is the same
    /// bits. Blood sees to it that such a value has all of itself in these words.
    ///
    /// Being words, it is `Send` and `Sync`. Blood lets no value in here that has to stay with its thread.
    #[derive(Clone, Copy)]
    #[repr(C)]
    pub struct Bits<const N: usize, const P: usize> {
        glue: Glue,
        words: [MaybeUninit<u64>; N],
    }

    /// A value of Blood. It is dropped and copied as Blood says.
    #[repr(transparent)]
    pub struct Any<const N: usize, const P: usize>(pub Bits<N, P>);

    impl<const N: usize, const P: usize> Bits<N, P> {
        /// Takes the value over whose words are at `from`. An address of Blood's has 64 bits on every target.
        #[inline(always)]
        pub unsafe fn take(glue: u64, from: *const u64) -> Self {
            unsafe {
                let glue = rt::mem::transmute::<usize, Glue>(glue as usize);
                let word = |i| from.cast::<MaybeUninit<u64>>().add(i).read_volatile();
                Bits { glue, words: rt::array::from_fn(word) }
            }
        }

        /// Gives the value away: all its words but the first go to `to[1]` and on, and the first one is returned.
        #[inline(always)]
        pub unsafe fn give(self, to: *mut u64) -> u64 {
            let words = self.words.as_ptr().cast::<u64>();
            unsafe {
                rt::ptr::copy_nonoverlapping(
                    words.add(1).cast::<MaybeUninit<u64>>(),
                    to.add(1).cast::<MaybeUninit<u64>>(),
                    N - 1,
                );
                // It can have padding, too.
                words.read_volatile()
            }
        }

        /// Gives the value away, all its words to `to` and on.
        #[inline(always)]
        pub unsafe fn give_all(self, to: *mut u64) {
            unsafe { to.cast::<[MaybeUninit<u64>; N]>().write(self.words) }
        }

        /// Where the value is.
        #[inline(always)]
        pub fn address(&self) -> u64 {
            self.words.as_ptr() as usize as u64
        }

        /// Where the value is, for Blood to put another one there. The glue fits that, too: it is of the same type.
        #[inline(always)]
        pub fn address_mut(&mut self) -> u64 {
            self.words.as_mut_ptr() as usize as u64
        }

        #[inline(always)]
        fn ask(&self, operation: u64, b: u64) -> u64 {
            unsafe { (self.glue)(operation, self.address(), b, rt::ptr::null()) }
        }

        /// The address of the function that knows the value.
        #[inline(always)]
        pub fn glue(&self) -> u64 {
            self.glue as usize as u64
        }
    }

    impl<const N: usize, const P: usize> Any<N, P> {
        /// See [`Bits::take`].
        #[inline(always)]
        pub unsafe fn take(glue: u64, from: *const u64) -> Self {
            Any(unsafe { Bits::take(glue, from) })
        }

        #[inline(always)]
        fn into_bits(self) -> Bits<N, P> {
            ManuallyDrop::new(self).0
        }

        /// See [`Bits::give`].
        #[inline(always)]
        pub unsafe fn give(self, to: *mut u64) -> u64 {
            unsafe { self.into_bits().give(to) }
        }

        /// See [`Bits::give_all`].
        #[inline(always)]
        pub unsafe fn give_all(self, to: *mut u64) {
            unsafe { self.into_bits().give_all(to) }
        }

        /// Where the value is.
        #[inline(always)]
        pub fn address(&self) -> u64 {
            self.0.address()
        }

        /// See [`Bits::address_mut`].
        #[inline(always)]
        pub fn address_mut(&mut self) -> u64 {
            self.0.address_mut()
        }
    }

    /// Both types: the words of a value and its glue.
    pub trait Stand {
        fn glue(&self) -> u64;
    }

    impl<const N: usize, const P: usize> Stand for Bits<N, P> {
        #[inline(always)]
        fn glue(&self) -> u64 {
            Bits::glue(self)
        }
    }

    impl<const N: usize, const P: usize> Stand for Any<N, P> {
        #[inline(always)]
        fn glue(&self) -> u64 {
            self.0.glue()
        }
    }

    /// In the place of `Any::type_id` of a type with a value of Blood in it: see `told_apart.rs`.
    #[cold]
    pub fn unknown_type<T: ?Sized>(_: &T) -> rt::any::TypeId {
        rt::panic!(
            "the library asks for the `TypeId` of a value of Blood that it keeps as `dyn Any`, and all types of Blood \
             are one to Rust"
        )
    }

    /// What becomes of the values of a list of Blood's: see [`list`].
    #[derive(Clone, Copy)]
    pub enum How {
        /// The list ends, and its values are Rust's.
        Taken = 0,
        /// They stay Blood's, and nothing may drop or change them.
        Lent = 1,
        /// They are Rust's until [`put_back`].
        Changed = 2,
    }

    /// Blood's list as one of Rust's, each value with its glue. `list` is the address of the values, how many there are,
    /// and for how many the block has room. Blood moves them all in one call.
    pub unsafe fn list<V: Stand>(glue: u64, list: [u64; 3], how: How) -> rt::vec::Vec<ManuallyDrop<V>> {
        let count = list[1] as usize;
        let mut all = rt::vec::Vec::<ManuallyDrop<V>>::with_capacity(count);
        let from = [list[0], list[1], list[2], how as u64, glue];
        unsafe {
            ask(glue, FILL_LIST, all.as_mut_ptr() as usize as u64, from.as_ptr() as usize as u64);
            all.set_len(count);
        }
        all
    }

    /// Frees the block of the list whose three words are at `from`.
    pub unsafe fn end_list(glue: u64, from: *const u64) {
        unsafe { ask(glue, END_LIST, from as usize as u64, 0) };
    }

    /// Moves the values back to where [`list`] has found them.
    pub unsafe fn put_back<V: Stand>(glue: u64, all: &[ManuallyDrop<V>], to: u64) {
        let to = [to, all.len() as u64];
        unsafe { ask(glue, EMPTY_LIST, all.as_ptr() as usize as u64, to.as_ptr() as usize as u64) };
    }

    /// A list of Blood's own with these values, as the three words of [`list`].
    pub fn give_list<V: Stand>(mut all: rt::vec::Vec<V>) -> [u64; 3] {
        // Every value of one type has the same glue here: the one that its container asks for, or one that does more.
        let rt::option::Option::Some(first) = all.first() else { return [0; 3] };
        let (glue, count) = (first.glue(), all.len());
        let mut to = [count as u64, 0, 0];
        unsafe {
            all.set_len(0);
            ask(glue, GIVE_LIST, all.as_ptr() as usize as u64, to.as_mut_ptr() as usize as u64);
        }
        to
    }

    /// Asks the function at `glue`, which need not be about a value.
    #[inline(always)]
    pub unsafe fn ask(glue: u64, operation: u64, a: u64, b: u64) -> u64 {
        let glue = unsafe { rt::mem::transmute::<usize, Glue>(glue as usize) };
        unsafe { glue(operation, a, b, rt::ptr::null()) }
    }

    impl<const N: usize, const P: usize> rt::ops::Drop for Any<N, P> {
        #[inline]
        fn drop(&mut self) {
            self.0.ask(DROP, 0);
        }
    }

    impl<const N: usize, const P: usize> rt::clone::Clone for Any<N, P> {
        #[inline]
        fn clone(&self) -> Self {
            let mut words = [MaybeUninit::uninit(); N];
            self.0.ask(CLONE, words.as_mut_ptr() as usize as u64);
            Any(Bits { glue: self.0.glue, words })
        }
    }

    // All else a value can do for its bits, and `Any` asks these.

    impl<const N: usize, const P: usize> rt::cmp::PartialEq for Any<N, P> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::Eq for Any<N, P> {}

    impl<const N: usize, const P: usize> rt::cmp::Ord for Any<N, P> {
        #[inline]
        fn cmp(&self, other: &Self) -> rt::cmp::Ordering {
            rt::cmp::Ord::cmp(&self.0, &other.0)
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialOrd for Any<N, P> {
        #[inline]
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::cmp::PartialOrd::partial_cmp(&self.0, &other.0)
        }
    }

    impl<const N: usize, const P: usize> rt::hash::Hash for Any<N, P> {
        #[inline]
        fn hash<H: rt::hash::Hasher>(&self, state: &mut H) {
            rt::hash::Hash::hash(&self.0, state)
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Display for Any<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::fmt::Display::fmt(&self.0, f)
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Debug for Any<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::fmt::Display::fmt(&self.0, f)
        }
    }

    impl<const N: usize, const P: usize> rt::default::Default for Any<N, P> {
        fn default() -> Self {
            Any(rt::default::Default::default())
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialEq for Bits<N, P> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            self.ask(EQ, other.address()) != 0
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::Eq for Bits<N, P> {}

    impl<const N: usize, const P: usize> rt::cmp::Ord for Bits<N, P> {
        #[inline]
        fn cmp(&self, other: &Self) -> rt::cmp::Ordering {
            match self.ask(CMP, other.address()) {
                0 => rt::cmp::Ordering::Less,
                1 => rt::cmp::Ordering::Equal,
                _ => rt::cmp::Ordering::Greater,
            }
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialOrd for Bits<N, P> {
        #[inline]
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::option::Option::Some(match self.ask(PARTIAL_CMP, other.address()) {
                0 => rt::cmp::Ordering::Less,
                1 => rt::cmp::Ordering::Equal,
                2 => rt::cmp::Ordering::Greater,
                _ => return rt::option::Option::None,
            })
        }
    }

    /// The `count` bytes at `address`, which need not be one if there are none.
    #[inline(always)]
    unsafe fn bytes<'a>(address: u64, count: u64) -> &'a [u8] {
        if count == 0 {
            return &[];
        }
        unsafe { rt::slice::from_raw_parts(address as usize as *const u8, count as usize) }
    }

    /// A list of words of Blood's, which ends also if the hash function panics.
    struct EndHashed {
        glue: Glue,
        place: u64,
    }

    impl rt::ops::Drop for EndHashed {
        fn drop(&mut self) {
            unsafe { (self.glue)(END_HASHED, self.place, 0, rt::ptr::null()) };
        }
    }

    impl<const N: usize, const P: usize> rt::hash::Hash for Bits<N, P> {
        #[inline]
        fn hash<H: rt::hash::Hasher>(&self, state: &mut H) {
            // Blood tells what the value is made of, and `state` hashes that. A digest of Blood's has no secret, so
            // whoever chooses the keys could choose ones that all meet, whatever `state` adds to it.
            let mut room = [MaybeUninit::<u64>::uninit(); 10];
            let place = room.as_mut_ptr() as usize as u64;
            let count = self.ask(HASH, place);
            // As far as `count` says, Blood has filled it.
            let word = |i: usize| unsafe { room[i].assume_init() };
            match count {
                1 => state.write_u64(word(0)),
                HASHED_TEXT => {
                    // As a `str` does it.
                    state.write(unsafe { bytes(word(0), word(1)) });
                    state.write_u8(0xff);
                }
                HASHED_LIST => {
                    let _end = EndHashed { glue: self.glue, place };
                    state.write(unsafe { bytes(word(8), word(9) * 8) });
                }
                count => state.write(unsafe { bytes(place, count * 8) }),
            }
        }
    }

    /// A text of Blood's, which ends also if what writes it panics.
    struct EndShown {
        glue: Glue,
        place: u64,
    }

    impl rt::ops::Drop for EndShown {
        fn drop(&mut self) {
            unsafe { (self.glue)(END_SHOWN, self.place, 0, rt::ptr::null()) };
        }
    }

    /// Blood has one text for a value.
    impl<const N: usize, const P: usize> rt::fmt::Display for Bits<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            let mut room = [MaybeUninit::<u64>::uninit(); 5];
            let place = room.as_mut_ptr() as usize as u64;
            // The text of a text is the value itself, and nothing has to end.
            let _end = (self.ask(SHOW, place) != 0).then_some(place).map(|place| EndShown { glue: self.glue, place });
            let (start, count) = unsafe { (room[0].assume_init(), room[1].assume_init()) };
            f.pad(unsafe { rt::str::from_utf8_unchecked(bytes(start, count)) })
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Debug for Bits<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::fmt::Display::fmt(self, f)
        }
    }

    /// How a value for one type parameter is made.
    ///
    /// Where Rust makes a value by itself, there is none that could bring the function. So the wrapper of a function
    /// whose bounds allow it says which one it is, for as long as the call lasts: see [`expect`]. The driver refuses each
    /// function that could give Rust something to make such a value with at another time.
    #[derive(Clone, Copy)]
    pub struct Making {
        pub glue: u64,
        /// The words that a value has in place.
        size: usize,
        /// What `serde_any` calls the type once it has been needed, and 0 before.
        pub shape: u64,
    }

    rt::thread_local! {
        /// For each type parameter of the running function of which Rust may make a value.
        static MAKING: [rt::cell::Cell<rt::option::Option<Making>>; 8] =
            const { [const { rt::cell::Cell::new(rt::option::Option::None) }; 8] };
    }

    /// Until this is dropped, an `Any<N, P>` or `Bits<N, P>` that Rust makes on this thread is of the type that the glue is for.
    pub struct Expected<const P: usize> {
        before: rt::option::Option<Making>,
        /// Not `Send`: it belongs to its thread.
        _thread: rt::marker::PhantomData<*const ()>,
    }

    /// # Safety
    /// `glue` is a function of Blood for the type of which each `Any<N, P>` in the call is, and it knows how to make one.
    #[inline]
    pub unsafe fn expect<const P: usize>(glue: u64, size: usize) -> Expected<P> {
        expected(rt::option::Option::Some(Making { glue, size, shape: 0 }))
    }

    /// Until this is dropped, none can be made: for a value that is dropped while another function runs.
    #[inline]
    pub fn expect_none<const P: usize>() -> Expected<P> {
        expected(rt::option::Option::None)
    }

    #[inline]
    fn expected<const P: usize>(making: rt::option::Option<Making>) -> Expected<P> {
        // A value can be dropped when its thread has ended already. Then nothing is made any more, either.
        let before = MAKING.try_with(|all| all[P].replace(making)).unwrap_or(rt::option::Option::None);
        Expected { before, _thread: rt::marker::PhantomData }
    }

    impl<const P: usize> rt::ops::Drop for Expected<P> {
        #[inline]
        fn drop(&mut self) {
            let _ = MAKING.try_with(|all| all[P].set(self.before));
        }
    }

    /// How the running function makes a value of `size` words, if this is its thread.
    #[inline]
    pub fn making<const P: usize>(size: usize) -> rt::option::Option<Making> {
        MAKING.with(|all| all[P].get()).filter(|making| making.size == size)
    }

    /// Keeps what the type is called, for the next value of the call.
    pub fn remember<const P: usize>(making: Making) {
        MAKING.with(|all| all[P].set(rt::option::Option::Some(making)));
    }

    /// Why there is none. Only where Blood drops an object of Rust's: `makers.rs` refuses all other code that would.
    pub const ELSEWHERE: &str =
        "the Rust library makes a Blood value where no call says of which type: on another thread, or in a drop";

    impl<const N: usize, const P: usize> rt::default::Default for Bits<N, P> {
        fn default() -> Self {
            let rt::option::Option::Some(making) = making::<P>(N) else { rt::panic!("{}", ELSEWHERE) };
            let mut words = [MaybeUninit::<u64>::uninit(); N];
            let to = words.as_mut_ptr();
            unsafe {
                ask(making.glue, MAKE, to as usize as u64, 0);
                Bits::take(making.glue, to.cast())
            }
        }
    }
}"#;

/// A type parameter that Blood gives.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Parameter {
    pub name: String,
    /// What Blood's type has to have: names from [`TRAITS`].
    pub needs: BTreeSet<&'static str>,
    /// Whether the numbers that the crate asks for stand for themselves here: see [`crate::exact::settle`].
    pub is_exact: bool,
}

impl Parameter {
    /// Whether Rust may make a value for it by itself.
    pub fn is_made(&self) -> bool {
        MADE.iter().any(|need| self.needs.contains(need))
    }

    pub fn uses_serde(&self) -> bool {
        self.needs.contains("read") || self.needs.contains("write")
    }
}

/// What a value of Blood can do in Rust: the name in the view, and the traits in Rust that ask for it.
const TRAITS: [(&str, &[Known]); 10] = [
    ("clone", &[Known::Lang(LangItem::Clone)]),
    ("copy", &[Known::Lang(LangItem::Copy)]),
    ("eq", &[Known::Lang(LangItem::PartialEq), Known::Named(sym::Eq)]),
    // Blood has one trait for both, which says of a value whether it is in no order, as NaN. Only code that asks for no
    // more than `PartialOrd` learns that.
    ("partial_ord", &[Known::Lang(LangItem::PartialOrd)]),
    ("ord", &[Known::Named(sym::Ord)]),
    ("hash", &[Known::Named(sym::Hash)]),
    // Blood has one text for a value.
    ("show", &[Known::Named(sym::Display), Known::Named(sym::Debug)]),
    ("default", &[Known::Named(sym::Default)]),
    ("write", &[Known::Serde("Serialize")]),
    ("read", &[Known::Serde("Deserialize"), Known::Serde("DeserializeOwned")]),
];

enum Known {
    Lang(LangItem),
    Named(Symbol),
    /// A trait of the crate, whichever of its two halves has it.
    Serde(&'static str),
}

/// Whether the trait is one of serde's.
pub fn is_of_serde(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    matches!(tcx.crate_name(trait_.krate).as_str(), "serde" | "serde_core")
}

/// What lets Rust make a value.
pub const MADE: [&str; 2] = ["read", "default"];

/// Of parameters with a higher number Rust cannot make one: `MAKING` in [`SOURCE`] has room for so many.
pub const MOST_MADE: usize = 8;

impl Known {
    fn is(&self, tcx: TyCtxt<'_>, trait_: DefId) -> bool {
        match self {
            Known::Lang(item) => tcx.is_lang_item(trait_, *item),
            Known::Named(name) => tcx.is_diagnostic_item(*name, trait_),
            Known::Serde(name) => is_of_serde(tcx, trait_) && tcx.item_name(trait_).as_str() == *name,
        }
    }
}

/// What the trait is called in the view.
pub fn known(tcx: TyCtxt<'_>, trait_: DefId) -> Option<&'static str> {
    TRAITS.iter().find(|(_, traits)| traits.iter().any(|t| t.is(tcx, trait_))).map(|(name, _)| *name)
}

/// What each value brings along whatever function takes it, if its type has it. Only a function that asks for it is
/// restricted to the types that do.
pub const BROUGHT: &str = "clone";

/// The two types that stand for Blood's: any one, and one that is `Copy`.
const STANDS: [&str; 2] = ["Any", "Bits"];

fn stand(tcx: TyCtxt<'_>, is_copy: bool) -> DefId {
    added(tcx, STANDS[is_copy as usize])
}

/// What has this name in the module that the driver adds.
fn added(tcx: TyCtxt<'_>, name: &str) -> DefId {
    let module = tcx.module_children_local(CRATE_DEF_ID).iter().find(|c| c.ident.as_str() == MODULE);
    let module = module.expect("a part of the crate").res.def_id().expect_local();
    let item = tcx.module_children_local(module).iter().find(|c| c.ident.as_str() == name);
    item.expect("an item of the module").res.def_id()
}

/// The function in [`SOURCE`] that stands where `Any::type_id` would.
pub fn unknown_type(tcx: TyCtxt<'_>) -> DefId {
    added(tcx, "unknown_type")
}

/// The type for the parameter number `p`, for values of `size` words, or of the type with this size.
pub fn stand_in(tcx: TyCtxt<'_>, size: usize, p: usize, is_copy: bool) -> Ty<'_> {
    if let Some(number) = exact::ty(tcx, size) {
        return number;
    }
    let number = |n: usize| GenericArg::from(ty::Const::from_target_usize(tcx, n as u64));
    Ty::new_adt(tcx, tcx.adt_def(stand(tcx, is_copy)), tcx.mk_args(&[number(size), number(p)]))
}

/// The number of the parameter that the type stands for, if it does, and whether its values are `Copy`.
fn stands_for<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<(usize, bool)> {
    let ty::Adt(adt, args) = ty.kind() else { return None };
    let is_ours = adt.did().is_local()
        && tcx.opt_item_name(tcx.parent(adt.did())).is_some_and(|name| name.as_str() == MODULE);
    let name = is_ours.then(|| tcx.item_name(adt.did()))?;
    let which = STANDS.iter().position(|stand| name.as_str() == *stand)?;
    Some((args.const_at(1).try_to_target_usize(tcx).expect("a number") as usize, which == 1))
}

/// The number of the parameter that the type stands for, if it does.
pub fn parameter<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<usize> {
    stands_for(tcx, ty).map(|(p, _)| p)
}

/// Whether the type is one that stands for Blood's, on any of the two ways: `Any` and `Bits` here, `Blood` of
/// `serde_bridge.rs`.
pub fn is_value<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let ty::Adt(adt, _) = ty.kind() else { return false };
    let item = adt.did();
    let names = [("Any", MODULE), ("Bits", MODULE), ("Blood", "serde_bridge")];
    is_added(tcx, item)
        && names.contains(&(tcx.item_name(item).as_str(), tcx.item_name(tcx.parent(item)).as_str()))
}

/// Whether the item is in one of the modules that the driver has added.
pub fn is_added(tcx: TyCtxt<'_>, item: DefId) -> bool {
    let Some(item) = item.as_local() else { return false };
    let mut module = tcx.parent_module_from_def_id(item);
    while !module.is_top_level_module() {
        let above = tcx.parent_module_from_def_id(module.to_local_def_id());
        if above.is_top_level_module() {
            return [MODULE, "__blood_wrappers"].contains(&tcx.item_name(module.to_def_id()).as_str());
        }
        module = above;
    }
    false
}

/// Whether `item` asks that its type parameter with this index is `Copy`, by itself or by a trait that says so.
pub fn is_copy(tcx: TyCtxt<'_>, item: DefId, index: u32) -> bool {
    let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
    elaborate(tcx, bounds).any(|bound| match bound.kind().skip_binder() {
        ClauseKind::Trait(of) => {
            of.self_ty().is_param(index) && tcx.is_lang_item(of.def_id(), LangItem::Copy)
        }
        _ => false,
    })
}

/// The parameters in the type, in the order of their numbers.
fn parameters<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> BTreeSet<usize> {
    ty.walk().filter_map(|part| parameter(tcx, part.as_type()?)).collect()
}

/// How the wrappers write the type where it can have any size, and be `Copy` or not: `wrappers::sized_function` knows this
/// text.
pub fn path(p: usize) -> String {
    format!("crate::{MODULE}::Any<N{p}, {p}>")
}

/// Every choice of a size for each parameter, the largest last. Where `is_exact` says so, the `exact` types count as sizes.
pub fn sizes(is_exact: &[bool], exact: &[usize]) -> Vec<Vec<usize>> {
    let mut all = vec![Vec::new()];
    for is_exact in is_exact {
        let each = [if *is_exact { exact } else { &[] }, &SIZES].concat();
        all = all.iter().flat_map(|some| each.iter().map(|n| [&some[..], &[*n]].concat())).collect();
    }
    all
}

/// How the wrappers write the type for a value of this size.
pub fn path_of_size(size: usize, p: usize, element: &Parameter) -> String {
    match exact::name(size) {
        Some(name) => name.into(),
        None => format!("crate::{MODULE}::{}<{size}, {p}>", STANDS[element.needs.contains("copy") as usize]),
    }
}

/// The arguments of `item` with a stand-in for each type, of `size` words, and `lifetime` for each lifetime.
pub fn arguments<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    size: impl Fn(usize) -> usize,
    mut lifetime: impl FnMut(&ty::GenericParamDef) -> GenericArg<'tcx>,
) -> GenericArgsRef<'tcx> {
    let mut types = 0;
    GenericArgs::for_item(tcx, item, |p, _| match p.kind {
        ty::GenericParamDefKind::Type { .. } => {
            types += 1;
            stand_in(tcx, size(types - 1), types - 1, is_copy(tcx, item, p.index)).into()
        }
        _ => lifetime(p),
    })
}

/// What each parameter needs, by its number.
pub type Needs = BTreeSet<(usize, &'static str)>;

/// What `bounds` ask of the parameters, or why no type of Blood can have it.
pub fn needs<'tcx>(tcx: TyCtxt<'tcx>, bounds: &[Clause<'tcx>]) -> Result<Needs, String> {
    let mut found = Needs::new();
    let mut left: Vec<(Clause<'tcx>, usize)> = bounds.iter().map(|b| (*b, 0)).collect();
    while let Some((bound, depth)) = left.pop() {
        // Each lifetime of a `for<'a>` is as good as any other here.
        match tcx.instantiate_bound_regions_with_erased(bound.kind()) {
            ClauseKind::Trait(of) => {
                let ty = of.self_ty();
                let all: BTreeSet<_> = of.trait_ref.args.types().flat_map(|ty| parameters(tcx, ty)).collect();
                if all.is_empty() || is_for_all(tcx, of.def_id()) {
                    continue;
                }
                let known = known(tcx, of.def_id());
                if let (Some(name), Some(p)) = (known, parameter(tcx, ty)) {
                    found.insert((p, name));
                    found.extend(implied(name).iter().map(|name| (p, *name)));
                } else if tcx.is_diagnostic_item(sym::Any, of.def_id()) {
                    return Err(TELLS_APART.into());
                } else if depth > 8 {
                    return Err(format!("it needs `{}`, which is too deep to follow", of.trait_ref));
                } else {
                    // An `impl` for other types that says more about these.
                    let env = generic::without_bounds();
                    // `Self::Item` in the bound of a trait's method, say.
                    let of_trait = tcx.erase_and_anonymize_regions(of.trait_ref);
                    let of_trait = tcx.try_normalize_erasing_regions(env, of_trait).unwrap_or(of_trait);
                    match tcx.codegen_select_candidate(env.as_query_input(of_trait)) {
                        Ok(rustc_middle::traits::ImplSource::UserDefined(by)) => {
                            let more = tcx.predicates_of(by.impl_def_id).instantiate(tcx, by.args);
                            left.extend(more.predicates.into_iter().map(|bound| (bound, depth + 1)));
                        }
                        // A `dyn Trait` has its functions with it, whatever they ask of the values.
                        Ok(rustc_middle::traits::ImplSource::Builtin(BuiltinImplSource::Object(_), _)) => {}
                        // What the compiler itself gives to a tuple, say, needs the same of its parts.
                        _ => match known {
                            Some(name) => found.extend(all.into_iter().map(|p| (p, name))),
                            None => return Err(format!("it needs `{}`", of.trait_ref)),
                        },
                    }
                }
            }
            _ => {}
        }
    }
    Ok(found)
}

/// What whoever has `need` has as well.
pub fn implied(need: &str) -> &'static [&'static str] {
    match need {
        "ord" => &["partial_ord", "eq"],
        "partial_ord" => &["eq"],
        _ => &[],
    }
}

/// Whether the text that the trait `of` gives for `ty` has the text of a value of Blood in it.
pub fn shows_values<'tcx>(tcx: TyCtxt<'tcx>, of: DefId, ty: Ty<'tcx>) -> bool {
    let bound = ty::TraitRef::new(tcx, of, [ty]).upcast(tcx);
    needs(tcx, &[bound]).map_or(true, |needs| needs.iter().any(|(_, need)| *need == "show"))
}

const TELLS_APART: &str =
    "it needs `T: Any`, with which Rust tells types apart, and all types of Blood are one to it";

/// Whether all types of Blood that a container may hold have the trait in Rust.
fn is_for_all(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    let lang = [
        LangItem::Sized,
        LangItem::Sync,
        LangItem::Unpin,
        LangItem::MetaSized,
        LangItem::PointeeSized,
        // Of the arguments of a closure, which are always one.
        LangItem::Tuple,
    ];
    lang.iter().any(|item| tcx.is_lang_item(trait_, *item)) || tcx.is_diagnostic_item(sym::Send, trait_)
}

/// The bounds that hold where `item` is called with `args`. Those on closures are for [`crate::closures`].
fn bounds<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> Vec<Clause<'tcx>> {
    let mut bounds = tcx.predicates_of(item).instantiate(tcx, args).predicates;
    bounds.retain(|bound| {
        let of = match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => of.self_ty(),
            ClauseKind::Projection(of) => of.projection_term.self_ty(),
            ClauseKind::TypeOutlives(of) => of.0,
            _ => return true,
        };
        !matches!(of.kind(), ty::Param(_))
    });
    bounds
}

/// What the method or function `item` needs.
pub fn needs_of<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> Result<Needs, String> {
    needs(tcx, &bounds(tcx, item, args))
}

/// What the `pub type` itself asks for, as in `pub type Queue<T: PartialEq> = ..`, and the type that it is for. Rust
/// ignores the first, and Blood does not.
pub fn written<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType) -> Result<Needs, String> {
    let alias = t.alias.expect("only a `pub type` has parameters for Blood");
    let args = arguments(tcx, alias, |_| WORDS, |_| tcx.lifetimes.re_erased.into());
    let mut all = needs(tcx, &bounds(tcx, alias, args))?;
    if let ty::Adt(adt, of_type) = tcx.type_of(alias).instantiate(tcx, args).kind() {
        // Its `Drop` has the same.
        all.extend(needs(tcx, &bounds(tcx, adt.did(), of_type))?);
    }
    Ok(all)
}

/// The parameters of which the function takes a value or a `Vec`, and not only a borrow of one.
pub fn taken<'tcx>(tcx: TyCtxt<'tcx>, inputs: &[Ty<'tcx>]) -> BTreeSet<usize> {
    let value = |ty: Ty<'tcx>| match *ty.kind() {
        ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Vec, adt.did()) => args.type_at(0),
        _ => ty,
    };
    inputs.iter().filter_map(|ty| parameter(tcx, value(*ty))).collect()
}

/// The parameters with a number from `count` on that are in the type.
pub fn new_in<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, count: usize) -> BTreeSet<usize> {
    let parts = ty.walk().filter_map(|part| part.as_type());
    parts.filter_map(|ty| parameter(tcx, ty)).filter(|p| *p >= count).collect()
}

/// The names of the type parameters that `item` has itself and for which `args` has new ones, after the first `count`.
pub fn new_parameters<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    args: GenericArgsRef<'tcx>,
    count: usize,
) -> Vec<Symbol> {
    let mut found: BTreeMap<usize, Symbol> = BTreeMap::new();
    for p in &tcx.generics_of(item).own_params {
        let Some(ty) = args[p.index as usize].as_type() else { continue };
        // A mark can have picked a type of the crate that has some in it.
        for part in new_in(tcx, ty, count) {
            let is_itself = parameter(tcx, ty) == Some(part);
            // An `impl Trait` has no name of its own.
            let name = match p.kind {
                ty::GenericParamDefKind::Type { synthetic: false, .. } if is_itself => p.name,
                _ if is_itself => Symbol::intern(&format!("T{}", p.index)),
                _ => Symbol::intern(&format!("T{part}")),
            };
            found.entry(part).or_insert(name);
        }
    }
    found.into_values().collect()
}

/// `K: hash, V: ..` as the parameters of a type or a function.
pub fn named(names: &[Symbol], needs: &Needs) -> Vec<Parameter> {
    let of = |p: usize| {
        let mut all: BTreeSet<_> = needs.iter().filter(|(q, _)| *q == p).map(|(_, name)| *name).collect();
        if all.contains("ord") {
            all.remove("partial_ord");
        }
        all
    };
    names
        .iter()
        .enumerate()
        .map(|(p, name)| Parameter { name: name.to_string(), needs: of(p), is_exact: false })
        .collect()
}

/// The bound in Rust that says the same.
pub fn spelled(name: &str) -> &'static str {
    match name {
        "copy" => "Copy",
        "eq" => "PartialEq",
        "ord" => "Ord",
        "partial_ord" => "PartialOrd",
        "hash" => "Hash",
        "show" => "Display",
        "default" => "Default",
        "write" => "Serialize",
        "read" => "DeserializeOwned",
        _ => "Clone",
    }
}

/// A type that a mark can name without an item of that name: the numbers, `bool`, `char` and `String`.
pub fn simple<'tcx>(tcx: TyCtxt<'tcx>, name: Symbol) -> Option<Ty<'tcx>> {
    let types = &tcx.types;
    Some(match name.as_str() {
        "u8" => types.u8,
        "u16" => types.u16,
        "u32" => types.u32,
        "u64" => types.u64,
        "usize" => types.usize,
        "i8" => types.i8,
        "i16" => types.i16,
        "i32" => types.i32,
        "i64" => types.i64,
        "isize" => types.isize,
        "f32" => types.f32,
        "f64" => types.f64,
        "bool" => types.bool,
        "char" => types.char,
        "str" => types.str_,
        "String" => tcx.type_of(tcx.lang_items().string()?).instantiate_identity(),
        _ => return None,
    })
}

/// How a call names the parameters that `item` has itself, if it has to: `::<.., _>`. The new ones have a name, and nothing
/// else says which list a result is that could be any.
pub fn named_in_call<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    args: GenericArgsRef<'tcx>,
    picked: impl Fn(Ty<'tcx>) -> Option<String>,
) -> String {
    let own = tcx.generics_of(item).own_params.iter();
    let of = own.filter_map(|p| match p.kind {
        ty::GenericParamDefKind::Type { synthetic: false, .. } => {
            let ty = args[p.index as usize].expect_ty();
            let is_list = matches!(ty.kind(), ty::Adt(adt, _) if tcx.is_diagnostic_item(sym::Vec, adt.did()));
            let signature = tcx.fn_sig(item).instantiate_identity().skip_binder();
            let is_used = |ty: &Ty<'tcx>| ty.walk().any(|part| part.as_type().is_some_and(|ty| ty.is_param(p.index)));
            Some(parameter(tcx, ty).map(path).or_else(|| match signature.inputs().iter().any(is_used) {
                true => None,
                false if is_list => Some("rt::vec::Vec<_>".into()),
                false => picked(ty),
            }))
        }
        ty::GenericParamDefKind::Const { .. } => {
            Some(args[p.index as usize].expect_const().try_to_target_usize(tcx).map(|number| number.to_string()))
        }
        _ => None,
    });
    let of: Vec<Option<String>> = of.collect();
    if of.iter().all(Option::is_none) {
        return String::new();
    }
    format!("::<{}>", of.into_iter().map(|path| path.unwrap_or("_".into())).collect::<Vec<_>>().join(", "))
}

/// Whether all bounds of `item` hold for `args`.
pub fn holds<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> bool {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(generic::without_bounds());
    let ocx = ObligationCtxt::new(&infcx);
    let cause = ObligationCause::dummy();
    let bounds = ocx.normalize(&cause, env, bounds(tcx, item, args));
    ocx.register_obligations(bounds.into_iter().map(|bound| Obligation::new(tcx, cause.clone(), env, bound)));
    ocx.evaluate_obligations_error_on_ambiguity().is_empty()
}

/// If `ty` is the type `t` with other parameters: which of them stands for each of `t`'s own. Without lifetimes.
pub fn matched<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType, ty: Ty<'tcx>) -> Option<Vec<usize>> {
    matched_if(tcx, t, ty, &|is_copy, other| is_copy == other)
}

/// Whether `ty` is the type `t` but for a bound `T: Copy`, which one of the two has.
pub fn differs_in_copy<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType, ty: Ty<'tcx>) -> bool {
    matched_if(tcx, t, ty, &|_, _| true).is_some() && matched(tcx, t, ty).is_none()
}

/// A container of values that are `Copy` is another type than one of any values, so `same` says whether two are one.
fn matched_if<'tcx>(
    tcx: TyCtxt<'tcx>,
    t: &ExposedType,
    ty: Ty<'tcx>,
    same: &dyn Fn(bool, bool) -> bool,
) -> Option<Vec<usize>> {
    let pattern = tcx.erase_and_anonymize_regions(t.ty(tcx));
    if t.elements.is_empty() {
        return (pattern == ty).then(Vec::new);
    }
    let mut found = vec![None; t.elements.len()];
    if !fits(tcx, pattern, ty, &mut found, same) {
        return None;
    }
    found.into_iter().collect()
}

fn fits<'tcx>(
    tcx: TyCtxt<'tcx>,
    pattern: Ty<'tcx>,
    ty: Ty<'tcx>,
    found: &mut [Option<usize>],
    same: &dyn Fn(bool, bool) -> bool,
) -> bool {
    if let Some((own, is_copy)) = stands_for(tcx, pattern) {
        let Some((p, _)) = stands_for(tcx, ty).filter(|(_, other)| same(is_copy, *other)) else {
            return false;
        };
        return *found[own].get_or_insert(p) == p;
    }
    let mut both = |a: Ty<'tcx>, b: Ty<'tcx>| fits(tcx, a, b, found, same);
    match (pattern.kind(), ty.kind()) {
        (ty::Adt(a, of_a), ty::Adt(b, of_b)) if a == b => {
            of_a.iter().zip(of_b.iter()).all(|(a, b)| match (a.as_type(), b.as_type()) {
                (Some(a), Some(b)) => both(a, b),
                _ => a == b,
            })
        }
        (ty::Ref(_, a, m), ty::Ref(_, b, n)) => m == n && both(*a, *b),
        (ty::Slice(a), ty::Slice(b)) => both(*a, *b),
        (ty::Array(a, m), ty::Array(b, n)) => m == n && both(*a, *b),
        (ty::Tuple(a), ty::Tuple(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| both(a, b)),
        _ => pattern == ty,
    }
}

/// The message with the names of the type parameters in place of their stand-ins.
pub fn readable(message: String, scope: &[Symbol]) -> String {
    let mut message = message;
    for (p, name) in scope.iter().enumerate() {
        for path in [format!("{MODULE}::"), String::new()] {
            for stand in STANDS {
                message = message.replace(&format!("{path}{stand}<{WORDS}, {p}>"), name.as_str());
            }
        }
    }
    message
}
