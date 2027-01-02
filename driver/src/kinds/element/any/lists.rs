    /// What becomes of the values of a list of Blood's: see [`list`].
    #[derive(Clone, Copy)]
    pub enum How {
        /// The list ends, and its values are Rust's.
        Taken = 0,
        /// They stay Blood's, and nothing may drop or change them.
        Lent = 1,
        /// They are Rust's until [`put_back`].
        Changed = 2,
    }

    /// Blood's list as one of Rust's, each value with its glue. `list` is the address of the values, how many there are,
    /// and for how many the block has room. Blood moves them all in one call, and gets to know how far one is from the next here.
    pub unsafe fn list<V: Stand>(glue: u64, list: [u64; 3], how: How) -> rt::vec::Vec<ManuallyDrop<V>> {
        let count = list[1] as usize;
        let mut all = rt::vec::Vec::<ManuallyDrop<V>>::with_capacity(count);
        let from = [list[0], list[1], list[2], how as u64, glue, rt::mem::size_of::<V>() as u64];
        unsafe {
            ask(glue, FILL_LIST, all.as_mut_ptr() as usize as u64, from.as_ptr() as usize as u64);
            all.set_len(count);
        }
        all
    }

    /// Frees the block of the list whose three words are at `from`.
    pub unsafe fn end_list(glue: u64, from: *const u64) {
        unsafe { ask(glue, END_LIST, from as usize as u64, 0) };
    }

    /// Moves the values back to where [`list`] has found them.
    pub unsafe fn put_back<V: Stand>(glue: u64, all: &[ManuallyDrop<V>], to: u64) {
        let to = [to, all.len() as u64, rt::mem::size_of::<V>() as u64];
        unsafe { ask(glue, EMPTY_LIST, all.as_ptr() as usize as u64, to.as_ptr() as usize as u64) };
    }

    /// A list of Blood's own with these values, as the three words of [`list`].
    pub fn give_list<V: Stand>(mut all: rt::vec::Vec<V>) -> [u64; 3] {
        // Every value of one type has the same glue here: the one that its container asks for, or one that does more.
        let rt::option::Option::Some(first) = all.first() else { return [0; 3] };
        let (glue, count) = (first.glue(), all.len());
        let mut to = [count as u64, rt::mem::size_of::<V>() as u64, 0];
        unsafe {
            all.set_len(0);
            ask(glue, GIVE_LIST, all.as_ptr() as usize as u64, to.as_mut_ptr() as usize as u64);
        }
        to
    }

    /// Asks the function at `glue`, which need not be about a value.
    #[inline(always)]
    pub unsafe fn ask(glue: u64, operation: u64, a: u64, b: u64) -> u64 {
        let glue = unsafe { rt::mem::transmute::<usize, Glue>(glue as usize) };
        unsafe { glue(operation, a, b, rt::ptr::null()) }
    }

