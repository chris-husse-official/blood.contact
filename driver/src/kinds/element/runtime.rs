//! What is pasted into a crate with a type parameter that Blood gives.

/// The module with the types that stand for Blood's, for the second run of the compiler: see [`super::declared`] for the first.
pub const SOURCE: &str = concat!(
    "mod __blood_any {\n",
    include_str!("any/bits.rs"),
    include_str!("any/lists.rs"),
    include_str!("any/traits.rs"),
    include_str!("any/making.rs"),
    include_str!("any/asked.rs"),
    include_str!("../apart/runtime.rs"),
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
        /// Which type parameter it stands for, or which type of Blood.
        const NUMBER: usize;
        unsafe fn take(glue: u64, from: *const u64) -> Self;
        #[inline(always)]
        unsafe fn lent(glue: u64, from: *const u64) -> rt::mem::ManuallyDrop<Self> {
            rt::mem::ManuallyDrop::new(unsafe { Self::take(glue, from) })
        }
        unsafe fn give(self, to: *mut u64) -> u64;
        unsafe fn give_all(self, to: *mut u64);
        fn address(&self) -> u64;
        fn address_mut(&mut self) -> u64;
        /// Where the first of them is, or 0 if there is none.
        #[inline(always)]
        fn start(all: &[Self]) -> u64 {
            all.first().map_or(0, Self::address)
        }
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

    /// What a wrapper says of a value that it lends, by its address: see `element/back.rs`.
    #[inline(always)]
    fn placed(address: u64) -> u64 {
        address
    }

    /// The same where it can be a value that Blood has lent for the call: then it says which. `given` has the number of each
    /// argument with such values, where the first one is, how many there are, and how far one is from the next.
    #[inline(always)]
    fn placed_among(address: u64, given: &[(u64, u64, usize, usize)]) -> u64 {
        for (number, start, count, size) in given {
            let far = address.wrapping_sub(*start);
            if far < (*count * *size) as u64 {
                return 1 << 63 | *number << 40 | far / *size as u64;
            }
        }
        address
    }

    /// An argument for `placed_among`.
    #[inline(always)]
    fn among<V: Value>(number: u64, all: &[V]) -> (u64, u64, usize, usize) {
        (number, V::start(all), all.len(), rt::mem::size_of::<V>())
    }

    /// Values that stay Blood's, as a `Vec`: a function may ask for a `&` of one. Nobody gets more than that, so it never grows
    /// and never drops them.
    struct Lent<'a, V> {
        all: rt::mem::ManuallyDrop<rt::vec::Vec<V>>,
        /// Whether the block is Rust's. Otherwise the values are where Blood has them.
        is_own: bool,
        blood: rt::marker::PhantomData<&'a [V]>,
    }

    impl<'a, V> Lent<'a, V> {
        #[inline(always)]
        fn there(all: &'a [V]) -> Self {
            let all = unsafe { rt::vec::Vec::from_raw_parts(all.as_ptr().cast_mut(), all.len(), all.len()) };
            Lent { all: rt::mem::ManuallyDrop::new(all), is_own: false, blood: rt::marker::PhantomData }
        }

        fn here(all: rt::vec::Vec<rt::mem::ManuallyDrop<V>>) -> Self {
            let (start, count, capacity) = all.into_raw_parts();
            // A `ManuallyDrop` is laid out like what it holds.
            let all = unsafe { rt::vec::Vec::from_raw_parts(start.cast(), count, capacity) };
            Lent { all: rt::mem::ManuallyDrop::new(all), is_own: true, blood: rt::marker::PhantomData }
        }
    }

    impl<V> rt::ops::Deref for Lent<'_, V> {
        type Target = rt::vec::Vec<V>;
        #[inline(always)]
        fn deref(&self) -> &rt::vec::Vec<V> {
            &self.all
        }
    }

    impl<V> rt::ops::Drop for Lent<'_, V> {
        #[inline]
        fn drop(&mut self) {
            if self.is_own {
                unsafe {
                    self.all.set_len(0);
                    rt::mem::ManuallyDrop::drop(&mut self.all);
                }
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

    /// A value that Rust changes: the words at `to` have it again at the end.
    struct ChangedValue<V: Value> {
        value: rt::mem::ManuallyDrop<V>,
        to: *mut u64,
    }

    impl<V: Value> rt::ops::Deref for ChangedValue<V> {
        type Target = V;
        #[inline(always)]
        fn deref(&self) -> &V {
            &self.value
        }
    }

    impl<V: Value> rt::ops::DerefMut for ChangedValue<V> {
        #[inline(always)]
        fn deref_mut(&mut self) -> &mut V {
            &mut self.value
        }
    }

    impl<V: Value> rt::ops::Drop for ChangedValue<V> {
        #[inline]
        fn drop(&mut self) {
            unsafe { rt::mem::ManuallyDrop::take(&mut self.value).give_all(self.to) };
        }
    }

    macro_rules! stands {
        ($Stand:ident) => {
    impl<const N: usize, const P: usize> Value for $Stand<N, P> {
        const WORDS: usize = N;
        const NUMBER: usize = P;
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
            Lent::here(unsafe { any::list::<Self>(glue, list, any::How::Lent) })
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
