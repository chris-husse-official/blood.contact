
    /// A value of Blood that a lookup compares with the keys, and that is of another type than they are: `Q` where the
    /// keys are `K: Borrow<Q>`. Its one word is the address of the value, and its glue knows both types.
    ///
    /// A key can be seen as one, too: `Bits` has the same two fields in front. So each of two that are compared says what it is.
    #[repr(transparent)]
    pub struct Asked(Bits<1, 0>);

    impl Asked {
        /// The address of the value and its glue are at `from`.
        #[inline(always)]
        pub unsafe fn new(from: *const u64) -> Self {
            Asked(unsafe { Bits::take(from.add(1).read(), from) })
        }

        #[inline(always)]
        fn is_asked(&self) -> bool {
            self.0.ask(IS_ASKED, 0) != 0
        }
    }

    impl<const N: usize, const P: usize> rt::borrow::Borrow<Asked> for Bits<N, P>
    where
        Self: rt::cmp::Eq + rt::hash::Hash,
    {
        #[inline(always)]
        fn borrow(&self) -> &Asked {
            const { assert!(N > 0) };
            // `repr(C)`: the glue and the first word. Nothing asks for more than the address of that.
            unsafe { &*rt::ptr::from_ref(self).cast::<Asked>() }
        }
    }

    impl<const N: usize, const P: usize> rt::borrow::Borrow<Asked> for Any<N, P>
    where
        Self: rt::cmp::Eq + rt::hash::Hash,
    {
        #[inline(always)]
        fn borrow(&self) -> &Asked {
            rt::borrow::Borrow::borrow(&self.0)
        }
    }

    impl rt::cmp::PartialEq for Asked {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            match (self.is_asked(), other.is_asked()) {
                // A call looks for one value.
                (true, true) => rt::ptr::eq(self, other),
                // Two keys, or the glue of the one that knows both types.
                (_, false) => self.0.ask(EQ, other.0.address()) != 0,
                (false, true) => other.0.ask(EQ, self.0.address()) != 0,
            }
        }
    }

    impl rt::cmp::Eq for Asked {}

    impl rt::hash::Hash for Asked {
        #[inline]
        fn hash<H: rt::hash::Hasher>(&self, state: &mut H) {
            rt::hash::Hash::hash(&self.0, state)
        }
    }
