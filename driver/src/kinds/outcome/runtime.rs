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
            const MOVES: bool = T::MOVES || E::MOVES;
            fn give(self, to: &mut Parcel) {
                match self {
                    Ok(value) => {
                        to.word(0);
                        value.give(to);
                    }
                    Err(error) => {
                        to.word(1);
                        error.give(to);
                    }
                }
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

/// For the method `causes` of an error: the texts of what caused it, the nearest first.
pub const CAUSES_OF: &str = r#"
    fn causes_of<E: rt::error::Error>(error: &E) -> rt::vec::Vec<rt::string::String> {
        let all = rt::iter::successors(error.source(), |cause| cause.source());
        rt::iter::Iterator::collect(rt::iter::Iterator::map(all, rt::string::ToString::to_string))
    }
"#;
