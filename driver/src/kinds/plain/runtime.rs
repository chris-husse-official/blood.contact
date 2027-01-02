//! What is pasted into the crate.

/// A `Bound` in a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        impl<T: Data> Data for rt::ops::Bound<T> {
            fn put(&self, to: &mut Parcel) {
                match self {
                    rt::ops::Bound::Included(end) => {
                        to.word(0);
                        end.put(to);
                    }
                    rt::ops::Bound::Excluded(end) => {
                        to.word(1);
                        end.put(to);
                    }
                    rt::ops::Bound::Unbounded => to.word(2),
                }
            }
            fn get(from: &mut Reader<'_>) -> Self {
                match from.word() {
                    0 => rt::ops::Bound::Included(T::get(from)),
                    1 => rt::ops::Bound::Excluded(T::get(from)),
                    _ => rt::ops::Bound::Unbounded,
                }
            }
        }
"#;
