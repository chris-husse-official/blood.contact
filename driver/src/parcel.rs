//! Data of any size as a stream, the same on every target. It is two buffers, each written and read once from front to
//! back: `u64` words, and the bytes of all texts one after the other.
//!
//! | Value | In the stream |
//! |---|---|
//! | scalar, `char` | one word, sign-extended or as its bits |
//! | `String` | its length; the bytes go to the texts |
//! | struct, tuple, array | its parts in order |
//! | enum, `Option`, `Result` | the number of the variant, then the parts of that one only |
//! | `Box` | what is in it |
//! | list, set | its length, then the elements |
//! | map | its length, then each key and its value |
//! | list of numbers or of structs that both languages lay out like C, in a result | its length, then the elements as Rust has them, filled up to a whole word |
//!
//! A **result** stays in Rust's buffers while Blood reads it. `out` gets six words: the start and the length of the
//! words and of the texts, and the two capacities. The capacities are 0 if the buffers belong to the thread, which
//! writes the next result into them. Otherwise the caller gives the six words to `0release` when it has read the
//! value.
//!
//! The **arguments** of one call share one stream, in the order of the parameters. The wrapper takes it after all
//! others: words, their number, texts, their length.
//!
//! What is in a list, a box or a map is one level deeper than what holds it. A value with more than [`DEPTH`] levels
//! does not cross: Rust panics before Blood gets to see it, and Blood traps before it calls Rust.

use crate::subset::{Data, Definition, Foreign, Passed};
use std::fmt::Write;

/// Reading a level takes both languages some stack. This many fit into a stack of 8 MB with a wide margin, whatever
/// the types and even without optimization.
pub const DEPTH: u32 = 1000;

/// The words in `out` for a result.
pub const WORDS: usize = 6;

const STREAM: &str = r#"
    mod stream {
        use super::rt;
        use rt::prelude::rust_2021::*;
        use rt::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
        use rt::hash::{BuildHasher, Hash};
        use rt::mem::MaybeUninit;

        /// A stream that is being written. Not every word is a number: the padding of a struct has no value.
        #[derive(Default)]
        pub struct Parcel {
            words: Vec<MaybeUninit<u64>>,
            text: String,
            depth: u32,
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

            #[inline]
            fn deeper(&mut self) {
                self.depth += 1;
                if self.depth > DEPTH {
                    rt::panic!("a value that is nested more than {DEPTH} levels deep cannot cross to Blood");
                }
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
        }

        impl<'a> Reader<'a> {
            pub fn new(words: &'a [u64], text: &'a str) -> Self {
                Reader { words: words.iter(), text }
            }

            #[inline]
            fn word(&mut self) -> u64 {
                match self.words.next() {
                    Some(word) => *word,
                    None => rt::panic!("the stream from Blood ends too early"),
                }
            }

            fn text(&mut self) -> &'a str {
                let (text, rest) = self.text.split_at(self.word() as usize);
                self.text = rest;
                text
            }

            /// The length of a list, as much of it as may be true before the elements are read.
            fn len(&mut self) -> (usize, usize) {
                let len = self.word() as usize;
                (len, len.min(self.words.len()))
            }
        }

        pub trait Data: Sized + 'static {
            fn put(&self, to: &mut Parcel);
            fn get(from: &mut Reader<'_>) -> Self;

            /// The elements of a list, without its length.
            fn put_all(list: &[Self], to: &mut Parcel) {
                to.deeper();
                list.iter().for_each(|one| one.put(to));
                to.depth -= 1;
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
                }
            )*};
        }
        numbers! {
            bool: w => w != 0, x => x as u64;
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
                }
            )*};
        }
        sizes! { usize, u64; isize, i64; }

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
                to.deeper();
                T::put(self, to);
                to.depth -= 1;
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
                let (len, sure) = from.len();
                let mut list = Vec::with_capacity(sure);
                list.extend((0..len).map(|_| T::get(from)));
                list
            }
        }

        impl<T: Data> Data for VecDeque<T> {
            fn put(&self, to: &mut Parcel) {
                to.word(self.len() as u64);
                to.deeper();
                self.iter().for_each(|one| one.put(to));
                to.depth -= 1;
            }
            fn get(from: &mut Reader<'_>) -> Self {
                Vec::get(from).into()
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
            to.deeper();
            for (key, value) in entries {
                key.put(to);
                value.put(to);
                len += 1;
            }
            to.depth -= 1;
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
                get_entries(from)
            }
        }

        impl<K: Data + Ord, V: Data> Data for BTreeMap<K, V> {
            fn put(&self, to: &mut Parcel) {
                put_entries(self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                get_entries(from)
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
            /// The buffers of the last result. Blood has read it before it calls Rust again.
            static KEPT: rt::cell::Cell<Parcel> = rt::cell::Cell::default();
        }
        /// The most bytes that a thread keeps.
        const KEEP: usize = 1 << 16;

        /// Writes a result, and to `out` where it is.
        pub unsafe fn pack<T: Data>(out: *mut u64, value: T) {
            // If this panics, the program ends. A value that is too deep to be written could be too deep to be dropped,
            // and would end it in a worse way.
            let value = rt::mem::ManuallyDrop::new(value);
            // A thread that is about to end has no buffers left.
            let mut parcel = KEPT.try_with(rt::cell::Cell::take).unwrap_or_default();
            value.put(&mut parcel);
            let Parcel { words, text, .. } = parcel;
            let (words, len, room) = words.into_raw_parts();
            let (text, text_len, text_room) = text.into_raw_parts();
            let mut parts = [words as usize, len, text as usize, text_len, 0, 0];
            let mut kept = false;
            if room * 8 + text_room <= KEEP {
                // Empty, but Blood still finds the value in them.
                let buffers = unsafe {
                    Parcel {
                        words: Vec::from_raw_parts(words, 0, room),
                        text: String::from_raw_parts(text, 0, text_room),
                        depth: 0,
                    }
                };
                let mut buffers = rt::mem::ManuallyDrop::new(buffers);
                // If the thread keeps nothing any more, they are still here.
                kept = KEPT.try_with(|k| k.set(rt::mem::take(&mut *buffers))).is_ok();
            }
            if !kept {
                (parts[4], parts[5]) = (room, text_room);
            }
            for (i, part) in parts.into_iter().enumerate() {
                unsafe { *out.add(i) = part as u64 };
            }
            rt::mem::drop(rt::mem::ManuallyDrop::into_inner(value));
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

/// The module with everything that writes and reads streams.
pub fn module(definitions: &[Definition], foreign: &[Foreign]) -> String {
    let mut source = format!("{STREAM}\n        const DEPTH: u32 = {DEPTH};\n");
    definitions.iter().for_each(|d| source += &implementation(d));
    for foreign in foreign {
        let (of, put, get) = match foreign {
            Foreign::Map { source, key, value } => (
                source,
                format!("put_entries::<{key}, {value}>(rt::iter::IntoIterator::into_iter(self), to);"),
                format!("get_entries::<{key}, {value}, Self>(from)"),
            ),
            Foreign::StandIn { source, by } => (
                source,
                format!("<{by} as Data>::put(&<{by} as rt::convert::From<&Self>>::from(self), to);"),
                format!("<Self as rt::convert::From<{by}>>::from(Data::get(from))"),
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
    if definition.is_enum {
        let open =
            if definition.is_open { "_ => rt::panic!(\"a variant that Blood does not know\") " } else { "" };
        put = format!("match self {{ {put}{open}}}");
        get = format!("match from.word() {{ {get}_ => rt::panic!(\"Blood knows other variants\") }}");
    }
    let flat = if definition.is_flat {
        "\n            fn put_all(list: &[Self], to: &mut Parcel) { to.block(list) }"
    } else {
        ""
    };
    implement(&definition.source, &put, &get, flat)
}

/// The expression for one argument, out of the stream `from`, and how the call takes it as the variable `name`.
pub fn argument(source: &str, passed: Passed, name: &str) -> (String, String) {
    let value = format!("<{source} as stream::Data>::get(&mut from)");
    let taken = match passed {
        Passed::ByValue => name.to_string(),
        Passed::ByRef => format!("&{name}"),
        Passed::AsSlice => format!("&{name}[..]"),
    };
    (value, taken)
}

/// The parameters that all streamed arguments of a call share.
pub const PARAMETERS: &str = "words: *const u64, words_len: u64, texts: *const u8, texts_len: u64";

/// The statement that starts to read them.
pub const READER: &str = "let mut from = unsafe { stream::Reader::new(slice(words, words_len as usize), \
     rt::str::from_utf8_unchecked(slice(texts, texts_len as usize))) };";

impl Data {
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
