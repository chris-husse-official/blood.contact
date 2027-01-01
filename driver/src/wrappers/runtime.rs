//! What every crate gets in front of its wrappers: the reply, panics, and buffers that change hands. What only one kind of value
//! needs, its own module has.

use crate::kinds::{outcome, scalar, slice};
use crate::subset::Crate;

pub fn source(krate: &Crate) -> String {
    [
        START,
        slice::runtime::SLICES,
        PARTS,
        slice::runtime::SIZED,
        scalar::runtime::TIMES,
        slice::runtime::GIVEN,
        END_BLOCK,
        HASH,
        outcome::runtime::TEXT_OF,
        if krate.uses_malloc { HAND_OVER } else { HAND_OVER_A_COPY },
        if krate.needs_allocator { super::allocator::ALLOCATOR } else { "" },
    ]
    .concat()
}

/// What a wrapper gives back, and how a panic becomes one.
const START: &str = r#"
    // Named here so that the wrappers do not depend on the edition or the prelude of the crate.
    extern crate std as rt;

    /// Calls a closure of Rust's.
    macro_rules! called {
        ($closure:expr $(, $argument:expr)*) => { ($closure)($($argument),*) };
    }

    #[repr(C)]
    pub struct Reply {
        status: u64,
        word: u64,
    }

    const PANICKED: Reply = Reply { status: 2, word: 0 };

    #[inline(always)]
    fn guard(call: impl rt::ops::FnOnce() -> Reply) -> Reply {
        match rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(call)) {
            rt::result::Result::Ok(reply) => reply,
            rt::result::Result::Err(payload) => panicked(payload),
        }
    }

    #[cold]
    #[inline(never)]
    fn panicked(payload: rt::boxed::Box<dyn rt::any::Any + rt::marker::Send>) -> Reply {
        // A payload can panic when it is dropped, and so can the payload of that panic.
        let dropped = rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(|| rt::mem::drop(payload)));
        if let rt::result::Result::Err(second) = dropped {
            rt::mem::forget(second);
        }
        PANICKED
    }
"#;

/// A buffer as three words.
const PARTS: &str = r#"
    fn parts<T>(buffer: rt::vec::Vec<T>) -> [u64; 3] {
        let (start, len, capacity) = buffer.into_raw_parts();
        [start as usize as u64, len as u64, capacity as u64]
    }
"#;

/// The end of a block.
const END_BLOCK: &str = r#"
    /// Frees a block of `malloc` that Blood has given away.
    unsafe fn end_block(at: u64) {
        unsafe extern "C" {
            fn free(block: *mut rt::ffi::c_void);
        }
        unsafe { free(at as usize as *mut rt::ffi::c_void) }
    }
"#;

/// For the method `hash`.
const HASH: &str = r#"
    fn hash_of<T: rt::hash::Hash>(value: &T) -> u64 {
        let mut hasher = rt::hash::DefaultHasher::new();
        value.hash(&mut hasher);
        rt::hash::Hasher::finish(&hasher)
    }
"#;

/// The buffer belongs to Blood from here on.
const HAND_OVER: &str = r#"
    use self::parts as hand_over;
"#;

/// The same if Rust's buffers are no blocks of `malloc`: Blood gets a copy that is one.
const HAND_OVER_A_COPY: &str = r#"
    fn hand_over<T: rt::marker::Copy>(buffer: rt::vec::Vec<T>) -> [u64; 3] {
        unsafe extern "C" {
            fn malloc(size: usize) -> *mut rt::ffi::c_void;
        }
        if buffer.is_empty() {
            return parts(rt::vec::Vec::<T>::new());
        }
        let layout = rt::alloc::Layout::for_value(buffer.as_slice());
        unsafe {
            let copy = malloc(layout.size()).cast::<T>();
            if copy.is_null() {
                rt::alloc::handle_alloc_error(layout);
            }
            rt::ptr::copy_nonoverlapping(buffer.as_ptr(), copy, buffer.len());
            [copy as usize as u64, buffer.len() as u64, buffer.len() as u64]
        }
    }
"#;
