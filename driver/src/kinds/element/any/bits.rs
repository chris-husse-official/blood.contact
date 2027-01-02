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
    const IS_ASKED: u64 = 21;
    /// Ends the text that a function of a trait in Blood has given: see `kinds/own_trait`.
    pub const END_TEXT: u64 = 22;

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

