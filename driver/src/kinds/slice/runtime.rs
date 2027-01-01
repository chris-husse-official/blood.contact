//! What is pasted into the crate.

/// A slice from an address and a length.
pub const SLICES: &str = r#"
    /// An empty slice may come with any pointer, null included.
    unsafe fn slice<'a, T>(start: *const T, len: usize) -> &'a [T] {
        if len == 0 { &[] } else { unsafe { rt::slice::from_raw_parts(start, len) } }
    }

    unsafe fn slice_mut<'a, T>(start: *mut T, len: usize) -> &'a mut [T] {
        if len == 0 { &mut [] } else { unsafe { rt::slice::from_raw_parts_mut(start, len) } }
    }
"#;

/// Lists of numbers whose size depends on the target.
pub const SIZED: &str = r#"
    /// For the integers whose size depends on the target: the same buffer where they have 64 bits.
    fn widened<T, U>(buffer: rt::vec::Vec<T>, widen: impl rt::ops::Fn(T) -> U) -> rt::vec::Vec<U> {
        buffer.into_iter().map(widen).collect()
    }

    /// A list of its own for Rust, of numbers whose size may depend on the target.
    fn sized<T: rt::convert::TryFrom<U>, U: rt::marker::Copy>(list: &[U]) -> rt::vec::Vec<T> {
        let fits = |x: &U| match T::try_from(*x) {
            rt::result::Result::Ok(x) => x,
            rt::result::Result::Err(_) => rt::panic!("a number from Blood does not fit this target"),
        };
        rt::iter::Iterator::collect(rt::iter::Iterator::map(list.iter(), fits))
    }
"#;

/// A list that Blood gives away.
pub const GIVEN: &str = r#"
    /// A list of its own for Rust, from a block that Blood has given away. There is none for an empty list.
    unsafe fn given_list<T: rt::marker::Copy>(at: u64, len: u64) -> rt::vec::Vec<T> {
        if len == 0 {
            return rt::vec::Vec::new();
        }
        let list = unsafe { slice(at as usize as *const T, len as usize) }.to_vec();
        unsafe { end_block(at) };
        list
    }

    /// The same for numbers whose size may depend on the target.
    unsafe fn given_sized<T: rt::convert::TryFrom<U>, U: rt::marker::Copy>(at: u64, len: u64) -> rt::vec::Vec<T> {
        sized(&unsafe { given_list::<U>(at, len) })
    }
"#;
