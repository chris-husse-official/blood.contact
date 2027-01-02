//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        macro_rules! tuples {
            ($($($part:ident)*;)*) => {$(
                #[allow(non_snake_case)]
                impl<$($part: Data),*> Data for ($($part,)*) {
                    fn put(&self, to: &mut Parcel) {
                        let ($($part,)*) = self;
                        $($part.put(to);)*
                    }
                    fn get(from: &mut Reader<'_>) -> Self {
                        ($($part::get(from),)*)
                    }
                    const MOVES: bool = $($part::MOVES)||*;
                    fn give(self, to: &mut Parcel) {
                        let ($($part,)*) = self;
                        $($part.give(to);)*
                    }
                }
            )*};
        }
        tuples! {
            A; A B; A B C; A B C D; A B C D E; A B C D E F; A B C D E F G; A B C D E F G H; A B C D E F G H I;
            A B C D E F G H I J; A B C D E F G H I J K; A B C D E F G H I J K L;
        }
"#;
