//! What is pasted into a crate with such containers.

/// What the wrappers do with a value for a type parameter if that is a number, which is the first bytes of its one word: every target that Blood has is little-endian.
pub const NUMBER: &str = "
    impl Value for @NUMBER@ {
        const WORDS: usize = 1;
        const NUMBER: usize = usize::MAX;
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
            Lent::there(unsafe { slice(from.cast(), count) })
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
