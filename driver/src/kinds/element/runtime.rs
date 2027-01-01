//! What is pasted into a crate with a type parameter that Blood gives.

/// The module with the types that stand for Blood's, for the second run of the compiler: see [`super::declared`] for the first.
pub const SOURCE: &str = concat!(
    "mod __blood_any {\n",
    include_str!("any/bits.rs"),
    include_str!("any/lists.rs"),
    include_str!("any/traits.rs"),
    include_str!("any/making.rs"),
    "}"
);

/// What the wrappers do with a value for a type parameter, whichever type stands for it. `@SERDE@` is for the crates in
/// which Rust writes or reads such values.
pub const VALUE: &str = "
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
