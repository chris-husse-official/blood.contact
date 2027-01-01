//! Whole numbers as themselves: `#[blood::expose(exact = [u64])] pub type Heap<T: Ord> = BinaryHeap<T>`.
//!
//! [`crate::erased`] has one Rust type for all types of Blood, and asks Blood whenever Rust compares or hashes a value.
//! For a number that is most of the work. So a crate can ask for its containers to be compiled for some numbers, too:
//! `BinaryHeap<u64>` next to `BinaryHeap<Any<..>>`. Blood's side is the same, and nobody who uses the library sees a
//! difference: the wrappers get the size of a value, and a number with a type of its own in Rust counts as a size.
//!
//! This holds for the type with the mark, and for every type that has values in common with it: a function that takes a
//! `Heap<T>` and a `Queue<T>` has one `T` for both. See [`settle`].
//!
//! Only whole numbers can do it. They are the same bytes on both sides, and have an order and a hash in both. A text
//! would have to move from Blood's memory to Rust's, which costs more than it saves.

use crate::marks::ExposedType;
use crate::subset::{Crate, Shape};
use rustc_middle::ty::{Ty, TyCtxt};
use std::collections::HashSet;
use std::fmt::Write;

const NUMBERS: [&str; 8] = ["u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64"];

/// The sizes from here on are those of the [`NUMBERS`].
const FIRST: usize = 16;

/// What counts as the size of the type with this name.
pub fn size(name: &str) -> Option<usize> {
    NUMBERS.iter().position(|n| *n == name).map(|i| FIRST + i)
}

/// The type with this size, if it is one of the [`NUMBERS`].
pub fn name(size: usize) -> Option<&'static str> {
    size.checked_sub(FIRST).map(|i| NUMBERS[i])
}

pub fn ty(tcx: TyCtxt<'_>, size: usize) -> Option<Ty<'_>> {
    let all = &tcx.types;
    let all = [all.u8, all.u16, all.u32, all.u64, all.i8, all.i16, all.i32, all.i64];
    size.checked_sub(FIRST).map(|i| all[i])
}

/// What the wrappers do with a value for a type parameter, whichever type stands for it. `@SERDE@` is for the crates in
/// which Rust writes or reads such values.
const VALUE: &str = "
    use crate::__blood_any::{self as any, Any, Bits};

    trait Value:
        rt::clone::Clone + rt::cmp::Eq + rt::cmp::Ord + rt::hash::Hash
        + rt::default::Default + rt::fmt::Debug + rt::fmt::Display
        + rt::marker::Send + rt::marker::Sync + rt::marker::Unpin@SERDE@ + 'static
    {
        const WORDS: usize;
        unsafe fn take(glue: u64, from: *const u64) -> Self;
        #[inline(always)]
        unsafe fn lent(glue: u64, from: *const u64) -> rt::mem::ManuallyDrop<Self> {
            rt::mem::ManuallyDrop::new(unsafe { Self::take(glue, from) })
        }
        unsafe fn give(self, to: *mut u64) -> u64;
        unsafe fn give_all(self, to: *mut u64);
        fn address(&self) -> u64;
        fn address_mut(&mut self) -> u64;
        /// The list of Blood's whose address, length and capacity are at `from`. It is Rust's from here on.
        unsafe fn take_list(glue: u64, from: *const u64) -> rt::vec::Vec<Self>;
        /// The `count` values at `from`, which stay Blood's.
        unsafe fn lend_list<'a>(glue: u64, from: *const u64, count: usize) -> Lent<'a, Self>;
        /// The same to be changed. Blood has them back at the end, whatever happens.
        unsafe fn change_list<'a>(glue: u64, from: *const u64, count: usize) -> Changed<'a, Self>;
        /// A list that is Blood's from here on, as three words.
        fn give_list(list: rt::vec::Vec<Self>) -> [u64; 3];
        /// Gives a list of `change_list` back.
        unsafe fn put_back(glue: u64, all: &[rt::mem::ManuallyDrop<Self>], to: u64);
    }

    enum Lent<'a, V> {
        There(&'a [V]),
        Here(rt::vec::Vec<rt::mem::ManuallyDrop<V>>),
    }

    impl<V> rt::ops::Deref for Lent<'_, V> {
        type Target = [V];
        #[inline(always)]
        fn deref(&self) -> &[V] {
            match self {
                Lent::There(all) => all,
                // A `ManuallyDrop` is laid out like what it holds.
                Lent::Here(all) => unsafe { rt::slice::from_raw_parts(all.as_ptr().cast(), all.len()) },
            }
        }
    }

    enum Changed<'a, V: Value> {
        There(&'a mut [V]),
        Here { all: rt::vec::Vec<rt::mem::ManuallyDrop<V>>, glue: u64, to: u64 },
    }

    impl<V: Value> rt::ops::Deref for Changed<'_, V> {
        type Target = [V];
        #[inline(always)]
        fn deref(&self) -> &[V] {
            match self {
                Changed::There(all) => all,
                Changed::Here { all, .. } => unsafe {
                    rt::slice::from_raw_parts(all.as_ptr().cast(), all.len())
                },
            }
        }
    }

    impl<V: Value> rt::ops::DerefMut for Changed<'_, V> {
        #[inline(always)]
        fn deref_mut(&mut self) -> &mut [V] {
            match self {
                Changed::There(all) => all,
                Changed::Here { all, .. } => unsafe {
                    rt::slice::from_raw_parts_mut(all.as_mut_ptr().cast(), all.len())
                },
            }
        }
    }

    impl<V: Value> rt::ops::Drop for Changed<'_, V> {
        #[inline]
        fn drop(&mut self) {
            if let Changed::Here { all, glue, to } = self {
                unsafe { V::put_back(*glue, all, *to) };
            }
        }
    }

    macro_rules! stands {
        ($Stand:ident) => {
    impl<const N: usize, const P: usize> Value for $Stand<N, P> {
        const WORDS: usize = N;
        #[inline(always)]
        unsafe fn take(glue: u64, from: *const u64) -> Self { unsafe { $Stand::take(glue, from) } }
        #[inline(always)]
        unsafe fn give(self, to: *mut u64) -> u64 { unsafe { $Stand::give(self, to) } }
        #[inline(always)]
        unsafe fn give_all(self, to: *mut u64) { unsafe { $Stand::give_all(self, to) } }
        #[inline(always)]
        fn address(&self) -> u64 { $Stand::address(self) }
        #[inline(always)]
        fn address_mut(&mut self) -> u64 { $Stand::address_mut(self) }
        unsafe fn take_list(glue: u64, from: *const u64) -> rt::vec::Vec<Self> {
            let all = unsafe { any::list::<Self>(glue, from.cast::<[u64; 3]>().read(), any::How::Taken) };
            let (start, len, capacity) = all.into_raw_parts();
            unsafe { rt::vec::Vec::from_raw_parts(start.cast(), len, capacity) }
        }
        unsafe fn lend_list<'a>(glue: u64, from: *const u64, count: usize) -> Lent<'a, Self> {
            let list = [from as usize as u64, count as u64, 0];
            Lent::Here(unsafe { any::list::<Self>(glue, list, any::How::Lent) })
        }
        unsafe fn change_list<'a>(glue: u64, from: *const u64, count: usize) -> Changed<'a, Self> {
            let to = from as usize as u64;
            let all = unsafe { any::list::<Self>(glue, [to, count as u64, 0], any::How::Changed) };
            Changed::Here { all, glue, to }
        }
        fn give_list(list: rt::vec::Vec<Self>) -> [u64; 3] { any::give_list(list) }
        unsafe fn put_back(glue: u64, all: &[rt::mem::ManuallyDrop<Self>], to: u64) {
            unsafe { any::put_back(glue, all, to) }
        }
    }
        };
    }
    stands!(Any);
    stands!(Bits);
";

/// The same for a number, which is the first bytes of its one word: every target that Blood has is little-endian.
const NUMBER: &str = "
    impl Value for @NUMBER@ {
        const WORDS: usize = 1;
        #[inline(always)]
        unsafe fn take(_: u64, from: *const u64) -> Self { unsafe { from.cast::<Self>().read() } }
        #[inline(always)]
        unsafe fn give(self, _: *mut u64) -> u64 { self as u64 }
        #[inline(always)]
        unsafe fn give_all(self, to: *mut u64) { unsafe { to.write(self as u64) } }
        #[inline(always)]
        fn address(&self) -> u64 { self as *const Self as usize as u64 }
        #[inline(always)]
        fn address_mut(&mut self) -> u64 { self as *mut Self as usize as u64 }
        // A list of numbers is the same on both sides, except for the block that it is in.
        unsafe fn take_list(glue: u64, from: *const u64) -> rt::vec::Vec<Self> {
            let [start, count, _] = unsafe { from.cast::<[u64; 3]>().read() };
            let all = unsafe { slice(start as usize as *const Self, count as usize) }.to_vec();
            unsafe { any::end_list(glue, from) };
            all
        }
        #[inline(always)]
        unsafe fn lend_list<'a>(_: u64, from: *const u64, count: usize) -> Lent<'a, Self> {
            Lent::There(unsafe { slice(from.cast(), count) })
        }
        #[inline(always)]
        unsafe fn change_list<'a>(_: u64, from: *const u64, count: usize) -> Changed<'a, Self> {
            Changed::There(unsafe { slice_mut(from.cast_mut().cast(), count) })
        }
        fn give_list(list: rt::vec::Vec<Self>) -> [u64; 3] {
            let [start, count, capacity] = hand_over(list);
            // The mark of a block of `malloc`, which no list of Blood's own has.
            [start, count, if capacity == 0 { 0 } else { capacity | 1 << 63 }]
        }
        unsafe fn put_back(_: u64, _: &[rt::mem::ManuallyDrop<Self>], _: u64) {}
    }
";

/// The part of the wrappers that says what a value can do, for a library with these `exact` types.
pub fn source(exact: &[usize], uses_serde: bool) -> String {
    let serde = if uses_serde { " + serde::Serialize + serde::de::DeserializeOwned" } else { "" };
    let mut source = VALUE.replace("@SERDE@", serde);
    for name in exact.iter().filter_map(|size| name(*size)) {
        source += &NUMBER.replace("@NUMBER@", name);
    }
    source
}

/// The types in the view, each with its size.
pub fn json(exact: &[usize]) -> String {
    let mut all = String::new();
    for size in exact {
        let comma = if all.is_empty() { "" } else { ", " };
        let name = name(*size).expect("the size of a number");
        write!(all, r#"{comma}{{"type": "{name}", "size": {size}}}"#).unwrap();
    }
    format!("[{all}]")
}

/// Says of each type parameter whether the exact types stand for themselves there: in the containers that ask for them, and
/// wherever their values may go. That is what a function says that has the same `T` in several containers, and then all of
/// them need to have the values in the same way. A function without any container has them, too: a list of numbers is the
/// same one in both languages then.
///
/// The other containers do without. Each number multiplies the instances of all their methods, and these are what most of
/// the time goes to when the library is built.
pub fn settle(krate: &mut Crate, marked: &[ExposedType]) {
    let count = |name: &str| marked.iter().find(|t| t.name.as_str() == name).map_or(0, |t| t.elements.len());
    let asks = marked.iter().filter(|t| t.is_exact);
    let mut exact: HashSet<(String, usize)> =
        asks.flat_map(|t| (0..t.elements.len()).map(|p| (t.name.to_string(), p))).collect();
    loop {
        let before = exact.len();
        for f in &mut krate.functions {
            // The parameters of a method begin with those of its type, also if it has no `self`.
            let own = f.owner.iter().flat_map(|name| (0..count(name)).map(|p| (name.clone(), p, p)));
            let shapes = f.parameters.iter().map(|(_, shape)| shape).chain([&f.result]).chain(&f.error);
            let objects: Vec<_> = shapes.flat_map(Shape::objects).collect();
            // Which parameter of the function is which one of the type.
            let used = objects.iter().flat_map(|object| {
                object.of.iter().enumerate().map(|(p, of)| {
                    let own = f.elements.iter().position(|e| e.name == *of);
                    (object.name.clone(), p, own.expect("a function has the parameters of its types"))
                })
            });
            let used: Vec<_> = used.chain(own).collect();
            if used.is_empty() {
                f.elements.iter_mut().for_each(|e| e.is_exact = !krate.exact.is_empty());
            }
            for (name, p, own) in &used {
                f.elements[*own].is_exact |= exact.contains(&(name.clone(), *p));
            }
            exact.extend(used.into_iter().filter(|u| f.elements[u.2].is_exact).map(|(name, p, _)| (name, p)));
        }
        if exact.len() == before {
            break;
        }
    }
    for shape in &mut krate.types {
        if let Shape::Object(object) = shape {
            for (p, element) in object.elements.iter_mut().enumerate() {
                element.is_exact = exact.contains(&(object.name.clone(), p));
            }
        }
    }
}
