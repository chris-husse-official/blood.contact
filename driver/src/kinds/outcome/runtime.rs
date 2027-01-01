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

/// The text of an error.
pub const TEXT_OF: &str = r#"
    fn text_of<E>(error: E, print: impl rt::ops::FnOnce(&E) -> rt::string::String) -> rt::string::String {
        let text = print(&error);
        // Here and not at the end of the function: if this panics, the text is freed.
        rt::mem::drop(error);
        text
    }
"#;
