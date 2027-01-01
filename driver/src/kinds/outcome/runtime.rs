//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        impl<T: Data, E: Data> Data for Result<T, E> {
            fn put(&self, to: &mut Parcel) {
                match self {
                    Ok(value) => {
                        to.word(0);
                        value.put(to);
                    }
                    Err(error) => {
                        to.word(1);
                        error.put(to);
                    }
                }
            }
            fn get(from: &mut Reader<'_>) -> Self {
                if from.word() == 0 { Ok(T::get(from)) } else { Err(E::get(from)) }
            }
        }
"#;
