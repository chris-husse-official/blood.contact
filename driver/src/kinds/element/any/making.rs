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
