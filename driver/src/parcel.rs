//! Data of any size as a stream, the same on every target. It is two buffers, each written and read once from front to
//! back: `u64` words, and the bytes of all texts one after the other.
//!
//! | Value | In the stream |
//! |---|---|
//! | scalar, `char` | one word, sign-extended or as its bits |
//! | `Duration` | one word, the nanoseconds |
//! | `String` | its length; the bytes go to the texts |
//! | struct, tuple, array | its parts in order |
//! | enum, `Option`, `Result` | the number of the variant, then the parts of that one only |
//! | `Box` | what is in it |
//! | list, set | its length, then the elements |
//! | map | its length, then each key and its value |
//! | list of numbers or of structs that both languages lay out like C | its length, then the elements as Rust has them, filled up to a whole word |
//!
//! A **result** stays in Rust's buffers while Blood reads it. The result of the wrapper is six words: the start and the length of the
//! words and of the texts, and the two capacities. The capacities are 0 if the buffers belong to the thread, which
//! writes the next result into them. Otherwise the caller gives the six words to `0release` when it has read the
//! value.
//!
//! The **arguments** of one call share one stream, in the order of the parameters. The wrapper takes it after all
//! others: words, their number, texts, their length.
//!
//! A type that can hold itself has no end of its own, so both languages look at how much stack is left before each
//! value of one. With less than [`margin`], Rust panics and Blood traps, before the stack itself ends the program.
//! What a program may nest thus depends on its stack and on the types, and on nothing else.

use crate::subset::{Data, Definition, Foreign, Passed};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// The stack that a value of a type that holds itself needs, up to the next one in it: room for a panic, and for the
/// functions in between, which have every field of each type in between in their frames. The sizes count as they are
/// on a 64-bit target, so the number is the same everywhere. Without optimization, both of Blood's backends need up to
/// three quarters of what [`frames`] says for `sqlparser`'s large types, and Rust less.
pub fn margin(definitions: &[Definition]) -> u64 {
    let recursive = definitions.iter().filter(|d| d.is_recursive);
    (1 << 16) + 2 * recursive.map(|d| frames(definitions, d)).max().unwrap_or(0)
}

/// The bytes of all fields of the type, and of those of what it holds that does not look at the stack itself.
fn frames(definitions: &[Definition], definition: &Definition) -> u64 {
    let fields = definition.variants.iter().flat_map(|v| &v.fields);
    let own = fields.clone().map(|(_, _, data)| data.frame(definitions)).sum::<u64>();
    let mut names = HashSet::new();
    fields.for_each(|(_, _, data)| data.names(&mut names));
    let held = definitions.iter().filter(|d| !d.is_recursive && names.contains(d.name.as_str()));
    own + held.map(|d| frames(definitions, d)).max().unwrap_or(0)
}

/// The names of the types that hold themselves, and of those that hold one of these.
pub fn recursive(definitions: &[Definition]) -> (HashSet<String>, HashSet<String>) {
    let held: HashMap<&str, HashSet<&str>> = definitions
        .iter()
        .map(|d| {
            let mut names = HashSet::new();
            d.variants.iter().flat_map(|v| &v.fields).for_each(|(_, _, data)| data.names(&mut names));
            (d.name.as_str(), names)
        })
        .collect();
    let mut reached = HashMap::new();
    for name in held.keys() {
        let (mut seen, mut next) = (HashSet::new(), vec![*name]);
        while let Some(name) = next.pop() {
            next.extend(held[name].iter().copied().filter(|other| seen.insert(*other)));
        }
        reached.insert(*name, seen);
    }
    let own: HashSet<&str> =
        reached.iter().filter(|(name, all)| all.contains(*name)).map(|(n, _)| *n).collect();
    let holders = reached.iter().filter(|(name, all)| own.contains(*name) || !all.is_disjoint(&own));
    let holders = holders.map(|(name, _)| name.to_string()).collect();
    (own.into_iter().map(String::from).collect(), holders)
}

/// The words that say where a result is.
pub const WORDS: usize = 6;

const STREAM: &str = r#"
    mod stream {
        use super::rt;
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

        pub trait Data: Sized + 'static {
            fn put(&self, to: &mut Parcel);
            fn get(from: &mut Reader<'_>) -> Self;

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

        macro_rules! numbers {
            ($($number:ident: $word:ident => $value:expr, $to:ident => $block:expr;)*) => {$(
                impl Data for $number {
                    #[inline]
                    fn put(&self, to: &mut Parcel) {
                        let $to = *self;
                        to.word($block);
                    }
                    #[inline]
                    fn get(from: &mut Reader<'_>) -> Self {
                        let $word = from.word();
                        $value
                    }
                    fn put_all(list: &[Self], to: &mut Parcel) {
                        to.block(list);
                    }
                    fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                        from.block()
                    }
                    unsafe fn is_valid(_: *const Self) -> bool {
                        true
                    }
                }
            )*};
        }
        numbers! {
            u8: w => w as u8, x => x as u64;
            u16: w => w as u16, x => x as u64;
            u32: w => w as u32, x => x as u64;
            u64: w => w, x => x;
            i8: w => w as i8, x => x as u64;
            i16: w => w as i16, x => x as u64;
            i32: w => w as i32, x => x as u64;
            i64: w => w as i64, x => x as u64;
            f32: w => f32::from_bits(w as u32), x => x.to_bits() as u64;
            f64: w => f64::from_bits(w), x => x.to_bits();
        }

        macro_rules! sizes {
            ($($size:ident, $wide:ident;)*) => {$(
                impl Data for $size {
                    #[inline]
                    fn put(&self, to: &mut Parcel) {
                        to.word(*self as u64);
                    }
                    #[inline]
                    fn get(from: &mut Reader<'_>) -> Self {
                        match <$size>::try_from(from.word() as $wide) {
                            Ok(size) => size,
                            Err(_) => rt::panic!("a number from Blood does not fit this target"),
                        }
                    }
                    #[cfg(target_pointer_width = "64")]
                    fn put_all(list: &[Self], to: &mut Parcel) {
                        to.block(list);
                    }
                    #[cfg(target_pointer_width = "64")]
                    fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                        from.block()
                    }
                    unsafe fn is_valid(_: *const Self) -> bool {
                        true
                    }
                }
            )*};
        }
        sizes! { usize, u64; isize, i64; }

        impl Data for bool {
            fn put(&self, to: &mut Parcel) {
                to.word(*self as u64);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.word() != 0
            }
            fn put_all(list: &[Self], to: &mut Parcel) {
                to.block(list);
            }
            fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                from.block()
            }
            unsafe fn is_valid(bytes: *const Self) -> bool {
                unsafe { bytes.cast::<u8>().read() < 2 }
            }
        }

        impl Data for char {
            fn put(&self, to: &mut Parcel) {
                to.word(*self as u64);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                match char::from_u32(from.word() as u32) {
                    Some(c) => c,
                    None => rt::panic!("a number from Blood is no `char`"),
                }
            }
        }

        impl Data for rt::time::Duration {
            fn put(&self, to: &mut Parcel) {
                to.word(super::nanoseconds(self));
            }
            fn get(from: &mut Reader<'_>) -> Self {
                super::duration(from.word())
            }
        }

        impl Data for () {
            fn put(&self, _: &mut Parcel) {}
            fn get(_: &mut Reader<'_>) -> Self {}
        }

        impl Data for String {
            fn put(&self, to: &mut Parcel) {
                to.text(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.text().to_owned()
            }
        }

        impl Data for rt::borrow::Cow<'static, str> {
            fn put(&self, to: &mut Parcel) {
                to.text(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                rt::borrow::Cow::Owned(from.text().to_owned())
            }
        }

        impl<T: Data> Data for Box<T> {
            fn put(&self, to: &mut Parcel) {
                T::put(self, to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                Box::new(T::get(from))
            }
        }

        impl<T: Data> Data for Option<T> {
            fn put(&self, to: &mut Parcel) {
                match self {
                    None => to.word(0),
                    Some(some) => {
                        to.word(1);
                        some.put(to);
                    }
                }
            }
            fn get(from: &mut Reader<'_>) -> Self {
                if from.word() == 0 { None } else { Some(T::get(from)) }
            }
        }

        impl<T: Data, E: Data> Data for Result<T, E> {
            fn put(&self, to: &mut Parcel) {
                match self {
                    Ok(value) => {
                        to.word(0);
                        value.put(to);
                    }
                    Err(error) => {
                        to.word(1);
                        error.put(to);
                    }
                }
            }
            fn get(from: &mut Reader<'_>) -> Self {
                if from.word() == 0 { Ok(T::get(from)) } else { Err(E::get(from)) }
            }
        }

        impl<T: Data> Data for Vec<T> {
            fn put(&self, to: &mut Parcel) {
                to.all(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                T::get_all(from)
            }
        }

        impl<T: Data> Data for VecDeque<T> {
            fn put(&self, to: &mut Parcel) {
                to.word(self.len() as u64);
                self.iter().for_each(|one| one.put(to));
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.each().into()
            }
        }

        impl<T: Data, const N: usize> Data for [T; N] {
            fn put(&self, to: &mut Parcel) {
                self.iter().for_each(|one| one.put(to));
            }
            fn get(from: &mut Reader<'_>) -> Self {
                rt::array::from_fn(|_| T::get(from))
            }
        }

        macro_rules! tuples {
            ($($($part:ident)*;)*) => {$(
                #[allow(non_snake_case)]
                impl<$($part: Data),*> Data for ($($part,)*) {
                    fn put(&self, to: &mut Parcel) {
                        let ($($part,)*) = self;
                        $($part.put(to);)*
                    }
                    fn get(from: &mut Reader<'_>) -> Self {
                        ($($part::get(from),)*)
                    }
                }
            )*};
        }
        tuples! { A B; A B C; A B C D; }

        /// Writes the entries of a map, whose number is only known at the end for some.
        fn put_entries<'a, K: Data + 'a, V: Data + 'a>(
            entries: impl Iterator<Item = (&'a K, &'a V)>,
            to: &mut Parcel,
        ) {
            let (at, mut len) = (to.words.len(), 0);
            to.word(0);
            for (key, value) in entries {
                key.put(to);
                value.put(to);
                len += 1;
            }
            to.words[at] = MaybeUninit::new(len);
        }

        /// Rust may take two keys for the same one that Blood does not.
        fn all_different(kept: usize, len: u64) {
            if kept as u64 != len {
                rt::panic!("{} of {len} keys from Blood are equal to another one in Rust", len - kept as u64);
            }
        }

        fn count(entries: impl Iterator) -> usize {
            match entries.size_hint() {
                (least, Some(most)) if least == most => least,
                _ => entries.count(),
            }
        }

        fn get_entries<K: Data, V: Data, M: FromIterator<(K, V)>>(from: &mut Reader<'_>) -> M
        where
            for<'a> &'a M: IntoIterator<Item = (&'a K, &'a V)>,
        {
            let len = from.word();
            let map: M = (0..len).map(|_| (K::get(from), V::get(from))).collect();
            all_different(count((&map).into_iter()), len);
            map
        }

        fn put_elements<'a, T: Data + 'a>(len: usize, set: impl Iterator<Item = &'a T>, to: &mut Parcel) {
            to.word(len as u64);
            set.for_each(|one| one.put(to));
        }

        impl<K: Data + Eq + Hash, V: Data, S: BuildHasher + Default + 'static> Data for HashMap<K, V, S> {
            fn put(&self, to: &mut Parcel) {
                put_entries(self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                get_entries::<K, V, Self>(from)
            }
        }

        impl<K: Data + Ord, V: Data> Data for BTreeMap<K, V> {
            fn put(&self, to: &mut Parcel) {
                put_entries(self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                get_entries::<K, V, Self>(from)
            }
        }

        impl<T: Data + Eq + Hash, S: BuildHasher + Default + 'static> Data for HashSet<T, S> {
            fn put(&self, to: &mut Parcel) {
                put_elements(self.len(), self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let len = from.word();
                let set: Self = (0..len).map(|_| T::get(from)).collect();
                all_different(set.len(), len);
                set
            }
        }

        impl<T: Data + Ord> Data for BTreeSet<T> {
            fn put(&self, to: &mut Parcel) {
                put_elements(self.len(), self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let len = from.word();
                let set: Self = (0..len).map(|_| T::get(from)).collect();
                all_different(set.len(), len);
                set
            }
        }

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
            if stack == 0 {
                value.put(&mut parcel);
                rt::mem::drop(value);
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

/// Where the stack of a thread ends. Only for a crate with types that hold themselves.
const STACK: &str = r#"
        /// Where the stack has come to, more or less.
        #[inline]
        fn here() -> usize {
            let here = 0u8;
            rt::hint::black_box(&raw const here).addr()
        }

        /// Stops a value that is nested too deeply, while there is still stack for that. A place below `stack` is on
        /// another stack than expected, as a sanitizer has them, and says nothing.
        #[inline]
        fn check(stack: usize) {
            if here().wrapping_sub(stack) < MARGIN {
                too_deep();
            }
        }

        #[cold]
        #[inline(never)]
        fn too_deep() -> ! {
            rt::panic!("a value for Blood or from there is nested so deeply that the stack has no room for it");
        }

        /// Where the stack ends for a value that is written: it may use half of what is left, so that there is as much
        /// again to drop it.
        #[inline]
        pub fn stack_to_write() -> usize {
            let end = stack_end();
            let half = here().saturating_sub(end) / 2;
            end + half.saturating_sub(MARGIN)
        }

        #[cfg(target_family = "wasm")]
        pub fn stack_end() -> usize {
            // Blood links the stack in front of everything else.
            0
        }

        /// The lowest address that the stack of this thread may use. Asked once per thread, for that takes some time.
        #[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple", windows))]
        #[inline]
        pub fn stack_end() -> usize {
            rt::thread_local! {
                static END: rt::cell::Cell<usize> = const { rt::cell::Cell::new(0) };
            }
            let known = END.get();
            if known != 0 {
                return known;
            }
            let end = ask().unwrap_or_else(assumed);
            END.set(end);
            end
        }

        #[cfg(not(any(
            target_family = "wasm",
            all(target_os = "linux", target_env = "gnu"),
            target_vendor = "apple",
            windows
        )))]
        #[inline]
        pub fn stack_end() -> usize {
            assumed()
        }

        /// For a system that does not say: threads have at least this much, as a rule.
        #[cfg(not(target_family = "wasm"))]
        fn assumed() -> usize {
            here().saturating_sub(1 << 19)
        }

        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        #[cold]
        fn ask() -> Option<usize> {
            unsafe extern "C" {
                fn pthread_self() -> usize;
                fn pthread_getattr_np(thread: usize, attributes: *mut u64) -> i32;
                fn pthread_attr_getstack(attributes: *const u64, start: *mut usize, size: *mut usize) -> i32;
                fn pthread_attr_getguardsize(attributes: *const u64, size: *mut usize) -> i32;
                fn pthread_attr_destroy(attributes: *mut u64) -> i32;
            }
            // More than any target needs for a `pthread_attr_t`.
            let mut attributes = [0u64; 32];
            let attributes = attributes.as_mut_ptr();
            let (mut start, mut size, mut guard) = (0, 0, 0);
            unsafe {
                if pthread_getattr_np(pthread_self(), attributes) != 0 {
                    return None;
                }
                let failed = pthread_attr_getstack(attributes, &mut start, &mut size)
                    | pthread_attr_getguardsize(attributes, &mut guard);
                pthread_attr_destroy(attributes);
                // Some versions count the guard as a part of the stack.
                (failed == 0).then_some(start + guard)
            }
        }

        #[cfg(target_vendor = "apple")]
        #[cold]
        fn ask() -> Option<usize> {
            unsafe extern "C" {
                fn pthread_self() -> usize;
                fn pthread_get_stackaddr_np(thread: usize) -> usize;
                fn pthread_get_stacksize_np(thread: usize) -> usize;
            }
            unsafe { pthread_get_stackaddr_np(pthread_self()).checked_sub(pthread_get_stacksize_np(pthread_self())) }
        }

        #[cfg(windows)]
        #[cold]
        fn ask() -> Option<usize> {
            unsafe extern "system" {
                fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
            }
            let (mut low, mut high) = (0, 0);
            unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
            Some(low)
        }
"#;

/// The module with everything that writes and reads streams.
pub fn module(definitions: &[Definition], foreign: &[Foreign]) -> String {
    let mut source = STREAM.to_string();
    if definitions.iter().any(|d| d.is_recursive) {
        let _ = write!(source, "{STACK}\n        const MARGIN: usize = {};\n", margin(definitions));
    }
    definitions.iter().for_each(|d| source += &implementation(d));
    for foreign in foreign {
        let (of, put, get) = match foreign {
            Foreign::Map { source, key, value } => (
                source,
                format!("put_entries::<{key}, {value}>(rt::iter::IntoIterator::into_iter(self), to);"),
                format!("get_entries::<{key}, {value}, Self>(from)"),
            ),
            Foreign::StandIn { source, by, is_made } => (
                source,
                format!("<{by} as Data>::put(&<{by} as rt::convert::From<&Self>>::from(self), to);"),
                if *is_made {
                    format!("<Self as rt::convert::From<{by}>>::from(Data::get(from))")
                } else {
                    // No function takes one: see `only_given`.
                    "let _ = from; rt::unreachable!()".into()
                },
            ),
        };
        let _ = write!(source, "{}", implement(of, &put, &get, ""));
    }
    source + "    }\n"
}

fn implement(of: &str, put: &str, get: &str, more: &str) -> String {
    format!(
        "
        impl Data for {of} {{
            fn put(&self, to: &mut Parcel) {{ {put} }}
            fn get(from: &mut Reader<'_>) -> Self {{ {get} }}{more}
        }}
"
    )
}

fn implementation(definition: &Definition) -> String {
    let (mut put, mut get) = (String::new(), String::new());
    for (number, variant) in definition.variants.iter().enumerate() {
        let path = if definition.is_enum { format!("Self::{}", variant.ident) } else { "Self".into() };
        // `S { 0: x }` is also right for a tuple.
        let fields = |value: &dyn Fn(usize) -> String| {
            let fields = variant.fields.iter().enumerate();
            fields.map(|(i, (_, ident, _))| format!("{ident}: {}, ", value(i))).collect::<String>()
        };
        let pattern = format!("{path} {{ {}}}", fields(&|i| format!("f{i}")));
        let made = format!("{path} {{ {}}}", fields(&|_| "Data::get(from)".into()));
        let parts: String = (0..variant.fields.len()).map(|i| format!("Data::put(f{i}, to); ")).collect();
        if definition.is_enum {
            let _ = write!(put, "{pattern} => {{ to.word({number}); {parts}}} ");
            let _ = write!(get, "{number} => {made}, ");
        } else {
            let _ = write!(put, "let {pattern} = self; {parts}");
            get += &made;
        }
    }
    let checked =
        |of: &str| if definition.is_recursive { format!("check({of}.stack); ") } else { String::new() };
    if definition.is_enum {
        let open =
            if definition.is_open { "_ => rt::panic!(\"a variant that Blood does not know\") " } else { "" };
        put = format!("match self {{ {put}{open}}}");
        get = format!("match from.word() {{ {get}_ => rt::panic!(\"Blood knows other variants\") }}");
    }
    let (put, get) = (checked("to") + &put, checked("from") + &get);
    let flat = if definition.is_flat {
        let field = |(_, ident, _): &(String, String, Data)| {
            format!(" && Data::is_valid(&raw const (*bytes).{ident})")
        };
        let checks: String = definition.variants[0].fields.iter().map(field).collect();
        format!(
            "
            fn put_all(list: &[Self], to: &mut Parcel) {{ to.block(list) }}
            fn get_all(from: &mut Reader<'_>) -> Vec<Self> {{ from.block() }}
            unsafe fn is_valid(bytes: *const Self) -> bool {{ unsafe {{ true{checks} }} }}"
        )
    } else {
        String::new()
    };
    implement(&definition.source, &put, &get, &flat)
}

/// The statement that every place needs in front of all others in which [`crate::encode::encode`] writes a value of this kind.
pub const KEPT: &str = "let mut kept = stream::Kept::default();";

/// The expression for one argument, out of the stream `from`, and how the call takes it as the variable `name`.
pub fn argument(source: &str, passed: Passed, name: &str) -> (String, String) {
    let value = format!("<{source} as stream::Data>::get(&mut from)");
    let taken = match passed {
        Passed::ByValue => name.to_string(),
        Passed::ByRef => format!("&{name}"),
        Passed::AsSlice => format!("&{name}[..]"),
        // Inside the call, so that an operation that goes on after it can have the texts and what borrows them.
        Passed::AsTexts => format!("&{name}.iter().map(rt::string::String::as_str).collect::<rt::vec::Vec<&str>>()[..]"),
    };
    (value, taken)
}

/// The parameters that all streamed arguments of a call share.
pub const PARAMETERS: &str = "words: *const u64, words_len: u64, texts: *const u8, texts_len: u64";

/// The statement that starts to read them. `is_deep` says whether one of them is of a type that holds itself.
pub fn reader(is_deep: bool) -> String {
    format!(
        "let mut from = unsafe {{ stream::Reader::new(slice(words, words_len as usize), \
         rt::str::from_utf8_unchecked(slice(texts, texts_len as usize)), {}) }};",
        stack(is_deep)
    )
}

/// How far down the stack may be used to read the arguments.
fn stack(is_deep: bool) -> &'static str {
    if is_deep { "stream::stack_end()" } else { "0" }
}

/// How far down it may be used to write a result.
pub fn stack_to_write(is_deep: bool) -> &'static str {
    if is_deep { "stream::stack_to_write()" } else { "0" }
}

impl Data {
    /// The names of all definitions in it.
    pub fn names<'a>(&'a self, names: &mut HashSet<&'a str>) {
        match self {
            Data::Named(name) => {
                names.insert(name);
            }
            Data::List { of, .. }
            | Data::Boxed(of)
            | Data::Option(of)
            | Data::Array(of, _)
            | Data::Set { of, .. } => of.names(names),
            Data::Result(a, b) | Data::Map { key: a, value: b, .. } => {
                a.names(names);
                b.names(names);
            }
            Data::Tuple(parts) => parts.iter().for_each(|part| part.names(names)),
            Data::Unit | Data::Scalar(_) | Data::String => {}
        }
    }

    /// Its bytes in memory, about as many as each language needs.
    fn size(&self, definitions: &[Definition]) -> u64 {
        match self {
            Data::Unit => 0,
            Data::Scalar(_) | Data::Boxed(_) => 8,
            Data::String | Data::List { .. } => 24,
            Data::Map { .. } | Data::Set { .. } => 64,
            Data::Option(some) => 8 + some.size(definitions),
            Data::Result(ok, error) => 8 + ok.size(definitions).max(error.size(definitions)),
            Data::Tuple(parts) => parts.iter().map(|part| part.size(definitions)).sum(),
            Data::Array(of, len) => of.size(definitions) * len,
            // Ends: what holds itself does so in a box, a list or a map.
            Data::Named(name) => {
                let definition = definitions.iter().find(|d| d.name == *name).expect("defined");
                let variants = definition.variants.iter();
                let sizes =
                    variants.map(|v| v.fields.iter().map(|(_, _, data)| data.size(definitions)).sum::<u64>());
                8 + sizes.max().unwrap_or(0)
            }
        }
    }

    /// What a function that makes such a value has of it in its frame: the value, and what goes into a box or a list
    /// before it is there.
    fn frame(&self, definitions: &[Definition]) -> u64 {
        let inside = match self {
            Data::Unit | Data::Scalar(_) | Data::String | Data::Named(_) => 0,
            Data::Boxed(of) | Data::List { of, .. } | Data::Set { of, .. } | Data::Option(of) => {
                of.frame(definitions)
            }
            // Its elements are made in place.
            Data::Array(of, _) => of.frame(definitions),
            Data::Result(a, b) | Data::Map { key: a, value: b, .. } => {
                a.frame(definitions) + b.frame(definitions)
            }
            Data::Tuple(parts) => parts.iter().map(|part| part.frame(definitions)).sum(),
        };
        self.size(definitions) + inside
    }

    /// The type for the view.
    pub fn json(&self, named: &dyn Fn(&str) -> String) -> String {
        let of = |kind: &str, of: &Data| format!(r#"{{"kind": "{kind}", "of": {}}}"#, of.json(named));
        match self {
            Data::Unit => r#"{"kind": "unit"}"#.into(),
            Data::Scalar(name) => format!(r#"{{"kind": "{name}"}}"#),
            Data::String => r#"{"kind": "string"}"#.into(),
            // `flat` also tells such a list from one that has a take function.
            Data::List { of: element, flat } => {
                format!(r#"{{"kind": "vec", "of": {}, "flat": {flat}}}"#, element.json(named))
            }
            Data::Boxed(inner) => of("box", inner),
            Data::Option(some) => of("option", some),
            Data::Result(ok, error) => {
                format!(r#"{{"kind": "result", "ok": {}, "error": {}}}"#, ok.json(named), error.json(named))
            }
            Data::Tuple(parts) => {
                let parts: Vec<_> = parts.iter().map(|part| part.json(named)).collect();
                format!(r#"{{"kind": "tuple", "parts": [{}]}}"#, parts.join(", "))
            }
            Data::Array(element, len) => {
                format!(r#"{{"kind": "array", "of": {}, "len": {len}}}"#, element.json(named))
            }
            Data::Map { key, value, sorted } => {
                let (key, value) = (key.json(named), value.json(named));
                format!(r#"{{"kind": "map", "key": {key}, "value": {value}, "sorted": {sorted}}}"#)
            }
            Data::Set { of: element, sorted } => {
                format!(r#"{{"kind": "set", "of": {}, "sorted": {sorted}}}"#, element.json(named))
            }
            Data::Named(name) => named(name),
        }
    }
}
