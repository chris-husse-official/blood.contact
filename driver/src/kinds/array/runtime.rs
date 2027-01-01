//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        impl<T: Data, const N: usize> Data for [T; N] {
            fn put(&self, to: &mut Parcel) {
                self.iter().for_each(|one| one.put(to));
            }
            fn get(from: &mut Reader<'_>) -> Self {
                rt::array::from_fn(|_| T::get(from))
            }
        }
"#;
