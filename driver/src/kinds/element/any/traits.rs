    impl<const N: usize, const P: usize> rt::ops::Drop for Any<N, P> {
        #[inline]
        fn drop(&mut self) {
            self.0.ask(DROP, 0);
        }
    }

    impl<const N: usize, const P: usize> rt::clone::Clone for Any<N, P> {
        #[inline]
        fn clone(&self) -> Self {
            let mut words = [MaybeUninit::uninit(); N];
            self.0.ask(CLONE, words.as_mut_ptr() as usize as u64);
            Any(Bits { glue: self.0.glue, words })
        }
    }

    // All else a value can do for its bits, and `Any` asks these.

    impl<const N: usize, const P: usize> rt::cmp::PartialEq for Any<N, P> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::Eq for Any<N, P> {}

    impl<const N: usize, const P: usize> rt::cmp::Ord for Any<N, P> {
        #[inline]
        fn cmp(&self, other: &Self) -> rt::cmp::Ordering {
            rt::cmp::Ord::cmp(&self.0, &other.0)
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialOrd for Any<N, P> {
        #[inline]
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::cmp::PartialOrd::partial_cmp(&self.0, &other.0)
        }
    }

    impl<const N: usize, const P: usize> rt::hash::Hash for Any<N, P> {
        #[inline]
        fn hash<H: rt::hash::Hasher>(&self, state: &mut H) {
            rt::hash::Hash::hash(&self.0, state)
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Display for Any<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::fmt::Display::fmt(&self.0, f)
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Debug for Any<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::fmt::Display::fmt(&self.0, f)
        }
    }

    impl<const N: usize, const P: usize> rt::default::Default for Any<N, P> {
        fn default() -> Self {
            Any(rt::default::Default::default())
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialEq for Bits<N, P> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            self.ask(EQ, other.address()) != 0
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::Eq for Bits<N, P> {}

    impl<const N: usize, const P: usize> rt::cmp::Ord for Bits<N, P> {
        #[inline]
        fn cmp(&self, other: &Self) -> rt::cmp::Ordering {
            match self.ask(CMP, other.address()) {
                0 => rt::cmp::Ordering::Less,
                1 => rt::cmp::Ordering::Equal,
                _ => rt::cmp::Ordering::Greater,
            }
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialOrd for Bits<N, P> {
        #[inline]
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::option::Option::Some(match self.ask(PARTIAL_CMP, other.address()) {
                0 => rt::cmp::Ordering::Less,
                1 => rt::cmp::Ordering::Equal,
                2 => rt::cmp::Ordering::Greater,
                _ => return rt::option::Option::None,
            })
        }
    }

    /// The `count` bytes at `address`, which need not be one if there are none.
    #[inline(always)]
    unsafe fn bytes<'a>(address: u64, count: u64) -> &'a [u8] {
        if count == 0 {
            return &[];
        }
        unsafe { rt::slice::from_raw_parts(address as usize as *const u8, count as usize) }
    }

    /// A list of words of Blood's, which ends also if the hash function panics.
    struct EndHashed {
        glue: Glue,
        place: u64,
    }

    impl rt::ops::Drop for EndHashed {
        fn drop(&mut self) {
            unsafe { (self.glue)(END_HASHED, self.place, 0, rt::ptr::null()) };
        }
    }

    impl<const N: usize, const P: usize> rt::hash::Hash for Bits<N, P> {
        #[inline]
        fn hash<H: rt::hash::Hasher>(&self, state: &mut H) {
            // Blood tells what the value is made of, and `state` hashes that. A digest of Blood's has no secret, so
            // whoever chooses the keys could choose ones that all meet, whatever `state` adds to it.
            let mut room = [MaybeUninit::<u64>::uninit(); 10];
            let place = room.as_mut_ptr() as usize as u64;
            let count = self.ask(HASH, place);
            // As far as `count` says, Blood has filled it.
            let word = |i: usize| unsafe { room[i].assume_init() };
            match count {
                1 => state.write_u64(word(0)),
                HASHED_TEXT => {
                    // As a `str` does it.
                    state.write(unsafe { bytes(word(0), word(1)) });
                    state.write_u8(0xff);
                }
                HASHED_LIST => {
                    let _end = EndHashed { glue: self.glue, place };
                    state.write(unsafe { bytes(word(8), word(9) * 8) });
                }
                count => state.write(unsafe { bytes(place, count * 8) }),
            }
        }
    }

    /// A text of Blood's, which ends also if what writes it panics.
    struct EndShown {
        glue: Glue,
        place: u64,
    }

    impl rt::ops::Drop for EndShown {
        fn drop(&mut self) {
            unsafe { (self.glue)(END_SHOWN, self.place, 0, rt::ptr::null()) };
        }
    }

    /// A copy of a text that Blood has.
    pub unsafe fn text(start: u64, count: u64) -> rt::string::String {
        unsafe { rt::borrow::ToOwned::to_owned(rt::str::from_utf8_unchecked(bytes(start, count))) }
    }

    /// Blood has one text for a value.
    impl<const N: usize, const P: usize> rt::fmt::Display for Bits<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            let mut room = [MaybeUninit::<u64>::uninit(); 5];
            let place = room.as_mut_ptr() as usize as u64;
            // The text of a text is the value itself, and nothing has to end.
            let _end = (self.ask(SHOW, place) != 0).then_some(place).map(|place| EndShown { glue: self.glue, place });
            let (start, count) = unsafe { (room[0].assume_init(), room[1].assume_init()) };
            f.pad(unsafe { rt::str::from_utf8_unchecked(bytes(start, count)) })
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Debug for Bits<N, P> {
        fn fmt(&self, f: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::fmt::Display::fmt(self, f)
        }
    }

