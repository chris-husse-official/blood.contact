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
                }
            )*};
        }
        tuples! { A B; A B C; A B C D; }
"#;
