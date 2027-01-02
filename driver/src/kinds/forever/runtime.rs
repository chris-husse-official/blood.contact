//! What is pasted into the crate for it.

pub const FOR_EVER: &str = r#"
    /// The same text, where nobody ever frees it.
    fn text_for_ever(text: &str) -> &'static str {
        // The bytes are those of a text.
        unsafe { rt::str::from_utf8_unchecked(slice_for_ever(text.as_bytes())) }
    }

    /// The same numbers, where nobody ever frees them. `T` is a number or a `bool`: all of its bytes say something, and where the
    /// same bytes stand for a `T` of this alignment, they are the same list.
    fn slice_for_ever<T: rt::marker::Copy>(list: &[T]) -> &'static [T] {
        static KEPT: rt::sync::Mutex<rt::collections::BTreeSet<(usize, &'static [u8])>> =
            rt::sync::Mutex::new(rt::collections::BTreeSet::new());
        let bytes = |list: &[T]| (rt::mem::align_of::<T>(), rt::ptr::from_ref(list).cast::<u8>(), rt::mem::size_of_val(list));
        let (align, start, size) = bytes(list);
        let mut kept = KEPT.lock().unwrap_or_else(rt::sync::PoisonError::into_inner);
        let found = kept.get(&(align, unsafe { slice(start, size) })).map(|(_, found)| *found);
        let found = found.unwrap_or_else(|| {
            let (align, start, size) = bytes(list.to_vec().leak());
            let copy: &'static [u8] = unsafe { slice(start, size) };
            kept.insert((align, copy));
            copy
        });
        unsafe { slice(found.as_ptr().cast(), list.len()) }
    }
"#;
