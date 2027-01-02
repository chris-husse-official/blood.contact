//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        impl<T: Data> Data for Option<T> {
            fn put(&self, to: &mut Parcel) {
                match self {
                    None => to.word(0),
                    Some(some) => {
                        to.word(1);
                        some.put(to);
                    }
                }
            }
            fn get(from: &mut Reader<'_>) -> Self {
                if from.word() == 0 { None } else { Some(T::get(from)) }
            }
            const MOVES: bool = T::MOVES;
            fn give(self, to: &mut Parcel) {
                match self {
                    None => to.word(0),
                    Some(some) => {
                        to.word(1);
                        some.give(to);
                    }
                }
            }
        }
"#;
