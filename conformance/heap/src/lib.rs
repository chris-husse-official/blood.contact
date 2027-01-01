//! How much of the heap is in use, for tests that nothing is left behind.

/// The bytes in blocks that `malloc` has given out and not got back. 0 where that is not known.
///
/// `mallinfo2` by itself counts as used what each thread keeps of the blocks it has freed, up to 16 of each size. How many
/// those are depends on the order of earlier calls, so the number can change though nothing is left behind. This takes
/// them out of there first and subtracts them.
///
/// What is left is not exact either: where `malloc` gets more memory from the system and it does not follow on what it has, it
/// counts 32 bytes between the two as used. So a test that wants nothing to be left behind has to try more than once.
pub fn in_use() -> u64 {
    #[cfg(target_env = "gnu")]
    {
        use std::ffi::c_void;
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            safe fn mallinfo2() -> Info;
            safe fn malloc(size: usize) -> *mut c_void;
            safe fn malloc_usable_size(block: *mut c_void) -> usize;
            fn free(block: *mut c_void);
        }
        /// The sizes that a thread keeps are 24, 40, .. 1032 bytes. It keeps 7 of each, or 16 since glibc 2.42.
        const SIZES: usize = 64;
        const OF_EACH: usize = 32;
        let mut taken = [[std::ptr::null_mut(); OF_EACH]; SIZES];
        let mut ours = 0;
        for (i, of_size) in taken.iter_mut().enumerate() {
            for block in of_size {
                *block = malloc(24 + 16 * i);
                // What `malloc` counts is the block and the word in front of it.
                ours += malloc_usable_size(*block) + 8;
            }
        }
        let Info(all) = mallinfo2();
        for block in taken.into_iter().flatten() {
            unsafe { free(block) };
        }
        // `uordblks`, and `hblkhd` for the blocks that are mapped.
        (all[7] + all[4] - ours) as u64
    }
    #[cfg(not(target_env = "gnu"))]
    0
}

#[cfg(all(test, target_env = "gnu"))]
mod tests {
    use super::in_use;
    use std::hint::black_box;

    /// Whether `run` leaves `want` bytes more in use. What it leaves it leaves each time. But the thread that started the
    /// test has a heap too, and `malloc` takes 32 bytes now and then: so one time out of five without them is enough.
    fn leaves(want: u64, run: impl Fn()) -> bool {
        (0..5).any(|_| {
            let before = in_use();
            run();
            in_use() == before + want
        })
    }

    #[test]
    fn what_is_freed_does_not_count_and_what_is_left_does() {
        let sizes = || (1..1500).step_by(7);
        for count in 1..40 {
            let run = || {
                let before = in_use();
                let all: Vec<Vec<Vec<u8>>> = sizes()
                    .map(|size| (0..count).map(|_| black_box(Vec::with_capacity(size))).collect())
                    .collect();
                assert!(in_use() > before);
                drop(all);
            };
            assert!(leaves(0, run), "after {count} of each size");
        }
        let one = || std::mem::forget(black_box(Box::new(1u64)));
        assert!(leaves(32, one) && !leaves(0, one));
    }
}
