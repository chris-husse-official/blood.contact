//! Rust source that is pasted into the crate for closures that Rust keeps.

pub const SOURCE: &str = r#"
    /// The state of a closure that Rust keeps, as Blood's own words, and the function to run with it. Dropping it drops
    /// the state.
    ///
    /// It is `Send` and `Sync` because Blood asks of the state what the bounds of the parameter say. Where they say
    /// nothing, no code can have relied on either: the closure's type is a parameter there, or a `dyn` without them.
    struct Kept {
        end: extern "C" fn(u64, *mut rt::ffi::c_void),
        /// Whether a call that has the state out to change it has not put it back.
        is_lost: rt::cell::Cell<bool>,
        // Blood's `Fn` closures may share a state that changes inside, an atomic one for example.
        words: rt::cell::UnsafeCell<[rt::mem::MaybeUninit<u64>; KEPT]>,
    }

    /// Eight words for the state, which is in a box if it is larger, and two for the function.
    const KEPT: usize = 10;

    unsafe impl Send for Kept {}
    unsafe impl Sync for Kept {}
    // Blood's code never unwinds, so no one sees a state that is half changed.
    impl rt::panic::UnwindSafe for Kept {}
    impl rt::panic::RefUnwindSafe for Kept {}

    impl Kept {
        /// Takes the state over whose words are at `from`.
        #[inline(always)]
        unsafe fn take(end: extern "C" fn(u64, *mut rt::ffi::c_void), from: *const u64) -> Self {
            let words = unsafe { from.cast::<rt::cell::UnsafeCell<_>>().read() };
            Kept { end, is_lost: rt::cell::Cell::new(false), words }
        }

        /// Where the state is.
        #[inline(always)]
        fn place(&self) -> u64 {
            self.words.get() as usize as u64
        }

        /// The same for a call that changes it. There is none if Blood stopped in the middle of another one.
        #[inline(always)]
        fn place_to_change(&self) -> u64 {
            if self.is_lost.get() {
                no_answer();
            }
            self.place()
        }

        /// Whether the other one is the same, word by word. Blood has written all of them.
        fn has_words_of(&self, other: &Self) -> bool {
            let words = |of: &Self| unsafe { of.words.get().cast::<[u64; KEPT]>().read() };
            words(self) == words(other)
        }

        /// Gives the state to Blood, which finds it at the address of the result.
        #[inline(always)]
        fn give(self) -> rt::mem::ManuallyDrop<Self> {
            rt::mem::ManuallyDrop::new(self)
        }
    }

    impl rt::ops::Drop for Kept {
        fn drop(&mut self) {
            if !self.is_lost.get() {
                (self.end)(self.place(), rt::ptr::null_mut());
            }
        }
    }

    /// The state that all copies of a `FnMut` have. One of them runs at a time, as if there were one closure in a mutex.
    struct Turns {
        kept: Kept,
        turn: rt::sync::Mutex<()>,
        runs_on: rt::sync::Mutex<Option<rt::thread::ThreadId>>,
    }

    struct Turn<'a> {
        of: &'a Turns,
        _turn: rt::sync::MutexGuard<'a, ()>,
    }

    impl Turns {
        fn new(kept: Kept) -> Self {
            Turns { kept, turn: rt::sync::Mutex::new(()), runs_on: rt::sync::Mutex::new(None) }
        }

        fn runs_on(&self) -> rt::sync::MutexGuard<'_, Option<rt::thread::ThreadId>> {
            self.runs_on.lock().unwrap_or_else(|error| error.into_inner())
        }

        /// Waits until no other copy runs.
        fn turn(&self) -> Turn<'_> {
            let here = Some(rt::thread::current().id());
            if *self.runs_on() == here {
                rt::panic!("a closure from Blood is called while it runs");
            }
            let turn = self.turn.lock().unwrap_or_else(|error| error.into_inner());
            *self.runs_on() = here;
            Turn { of: self, _turn: turn }
        }
    }

    impl rt::ops::Deref for Turn<'_> {
        type Target = Kept;
        fn deref(&self) -> &Kept {
            &self.of.kept
        }
    }

    impl rt::ops::Drop for Turn<'_> {
        fn drop(&mut self) {
            *self.of.runs_on() = None;
        }
    }
"#;
