//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        impl Data for String {
            fn put(&self, to: &mut Parcel) {
                to.text(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.text().to_owned()
            }
        }

        impl Data for rt::borrow::Cow<'static, str> {
            fn put(&self, to: &mut Parcel) {
                to.text(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                rt::borrow::Cow::Owned(from.text().to_owned())
            }
        }
"#;
