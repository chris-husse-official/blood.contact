//! The stream itself, as it is pasted into the crate. What each kind of value is in it, its own module says.

use crate::kinds::{array, data, object, option, outcome, plain, range, scalar, text, tuple};

/// The inside of the module `stream`, without the types of the crate.
pub fn source() -> String {
    [
        BASE,
        scalar::runtime::STREAM,
        text::runtime::STREAM,
        data::runtime::BOXED,
        option::runtime::STREAM,
        outcome::runtime::STREAM,
        data::runtime::LISTS,
        data::runtime::LENT,
        array::runtime::STREAM,
        tuple::runtime::STREAM,
        range::runtime::STREAM,
        plain::runtime::STREAM,
        data::runtime::MAPS,
        data::lent::STREAM,
        object::streamed::STREAM,
        RESULTS,
    ]
    .concat()
}

/// Writing and reading, and what each type has to say: `Data`.
const BASE: &str = r#"
    mod stream {
        use super::{known, rt};
        use self::rt::prelude::rust_2021::*;
        use self::rt::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
        use self::rt::hash::{BuildHasher, Hash};
        use self::rt::mem::MaybeUninit;

        /// A stream that is being written. Not every word is a number: the padding of a struct has no value.
        #[derive(Default)]
        pub struct Parcel {
            words: Vec<MaybeUninit<u64>>,
            text: String,
            stack: usize,
        }

        impl Parcel {
            #[inline]
            fn word(&mut self, word: u64) {
                self.words.push(MaybeUninit::new(word));
            }

            fn text(&mut self, text: &str) {
                self.word(text.len() as u64);
                self.text.push_str(text);
            }

            fn all<T: Data>(&mut self, list: &[T]) {
                self.word(list.len() as u64);
                T::put_all(list, self);
            }

            fn block<T>(&mut self, list: &[T]) {
                let bytes = rt::mem::size_of_val(list);
                let words = bytes.div_ceil(8);
                self.words.reserve(words);
                let end = self.words.len();
                // The words have no values yet, and need none.
                unsafe {
                    let to = self.words.as_mut_ptr().add(end).cast::<u8>();
                    rt::ptr::copy_nonoverlapping(list.as_ptr().cast::<u8>(), to, bytes);
                    self.words.set_len(end + words);
                }
            }
        }

        /// A stream that is being read. Blood has written it, but nothing here relies on that: a wrong one is a panic.
        pub struct Reader<'a> {
            words: rt::slice::Iter<'a, u64>,
            text: &'a str,
            stack: usize,
        }

        impl<'a> Reader<'a> {
            /// `stack` is where the stack ends, if a value may need to know.
            pub fn new(words: &'a [u64], text: &'a str, stack: usize) -> Self {
                Reader { words: words.iter(), text, stack }
            }

            #[inline]
            fn word(&mut self) -> u64 {
                match self.words.next() {
                    Some(word) => *word,
                    None => too_long(),
                }
            }

            fn text(&mut self) -> &'a str {
                let (text, rest) = self.text.split_at(self.word() as usize);
                self.text = rest;
                text
            }

            /// A list whose elements were written one after the other.
            fn each<T: Data>(&mut self) -> Vec<T> {
                let len = self.word();
                // As much room as may be needed before the elements are read.
                let mut list = Vec::with_capacity((len as usize).min(self.words.len()));
                list.extend((0..len).map(|_| T::get(self)));
                list
            }

            /// A list that Blood has written as it is in memory, for a type that both lay out in the same way.
            fn block<T: Data>(&mut self) -> Vec<T> {
                let len = self.word();
                let size = len.checked_mul(rt::mem::size_of::<T>() as u64);
                let words = self.words.as_slice();
                let (Some(size), Ok(len)) = (size, usize::try_from(len)) else { too_long() };
                if size.div_ceil(8) > words.len() as u64 {
                    too_long()
                }
                self.words = words[size.div_ceil(8) as usize..].iter();
                let mut list = Vec::with_capacity(len);
                // Any bytes are a number, and `is_valid` looks at those that are none. Words have the alignment.
                unsafe {
                    let start = words.as_ptr().cast::<T>();
                    if !(0..len).all(|i| T::is_valid(start.add(i))) {
                        rt::panic!("the bytes of a list from Blood are no values of its type");
                    }
                    rt::ptr::copy_nonoverlapping(start, list.as_mut_ptr(), len);
                    list.set_len(len);
                }
                list
            }
        }

        #[cold]
        fn too_long() -> ! {
            rt::panic!("the stream from Blood ends too early")
        }

        /// One that borrows, as a `Cow` can, is written like one that does not, and what is read owns all it has.
        pub trait Data: Sized {
            fn put(&self, to: &mut Parcel);
            fn get(from: &mut Reader<'_>) -> Self;

            /// Whether an object is in it that has one owner. Then it is written by [`Self::give`] alone.
            const MOVES: bool = false;

            /// Writes the value and ends it, or moves it into the stream: then Blood has it.
            fn give(self, to: &mut Parcel) {
                self.put(to);
            }

            /// The elements of a list, without its length.
            fn put_all(list: &[Self], to: &mut Parcel) {
                list.iter().for_each(|one| one.put(to));
            }

            /// A list, with its length.
            fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                from.each()
            }

            /// Whether the bytes there are a value, for a type of which a list is one block. Each such type says it, so
            /// that one of any other kind in a block is refused, and never goes unchecked.
            ///
            /// # Safety
            /// They have to be initialized.
            unsafe fn is_valid(_: *const Self) -> bool {
                false
            }
        }
"#;

/// How a result gets to Blood, and its buffers back.
const RESULTS: &str = r#"
        rt::thread_local! {
            /// The buffers of the last result, for the next one.
            static KEPT: rt::cell::Cell<Parcel> = rt::cell::Cell::default();
        }
        /// The most bytes that a thread keeps.
        const KEEP: usize = 1 << 16;

        /// The buffers of a result that Blood has yet to read, though the thread keeps them. They are the thread's again when
        /// this is dropped, and nothing of the crate may run after that: the end of the value or of an argument can call
        /// Blood, which can call Rust, whose result would take the place of this one. So a wrapper makes this before all else.
        #[derive(Default)]
        pub struct Kept(Option<rt::mem::ManuallyDrop<Parcel>>);

        impl Drop for Kept {
            #[inline]
            fn drop(&mut self) {
                if let Some(parcel) = &mut self.0 {
                    // What Blood has called meanwhile may have left others there, which it has read by now.
                    let _ = KEPT.try_with(|kept| kept.set(rt::mem::take(&mut **parcel)));
                }
            }
        }

        /// Writes a result, and says where it is.
        pub fn pack<T: Data>(value: T, stack: usize, kept: &mut Kept) -> [u64; 6] {
            // A thread that is about to end has no buffers any more.
            let known = KEPT.try_with(rt::cell::Cell::take);
            let keeps = known.is_ok() && kept.0.is_none();
            let mut parcel = known.unwrap_or_default();
            parcel.stack = stack;
            if stack == 0 || T::MOVES {
                value.give(&mut parcel);
            } else {
                // One that is too deep to be written could be too deep to be dropped, which would end the program in a worse
                // way than the panic.
                let value = rt::mem::ManuallyDrop::new(value);
                value.put(&mut parcel);
                rt::mem::drop(rt::mem::ManuallyDrop::into_inner(value));
            }
            let Parcel { words, text, .. } = parcel;
            let (words, len, room) = words.into_raw_parts();
            let (text, text_len, text_room) = text.into_raw_parts();
            let mut parts = [words as usize, len, text as usize, text_len, room, text_room];
            if keeps && room * 8 + text_room <= KEEP {
                // Empty, but Blood still finds the value in them.
                let buffers = unsafe {
                    Parcel {
                        words: Vec::from_raw_parts(words, 0, room),
                        text: String::from_raw_parts(text, 0, text_room),
                        stack: 0,
                    }
                };
                kept.0 = Some(rt::mem::ManuallyDrop::new(buffers));
                (parts[4], parts[5]) = (0, 0);
            }
            parts.map(|part| part as u64)
        }

        /// Frees the buffers that [`pack`] has given away.
        pub unsafe fn release(parts: *const u64) {
            unsafe {
                let part = |i| *parts.add(i) as usize;
                rt::mem::drop(Vec::from_raw_parts(part(0) as *mut MaybeUninit<u64>, 0, part(4)));
                rt::mem::drop(String::from_raw_parts(part(2) as *mut u8, 0, part(5)));
            }
        }
"#;
