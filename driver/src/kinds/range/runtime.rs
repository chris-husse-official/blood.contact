//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        impl<T: Data> Data for rt::ops::Range<T> {
            fn put(&self, to: &mut Parcel) {
                self.start.put(to);
                self.end.put(to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let start = T::get(from);
                rt::ops::Range { start, end: T::get(from) }
            }
        }

        impl<T: Data> Data for rt::ops::RangeInclusive<T> {
            fn put(&self, to: &mut Parcel) {
                self.start().put(to);
                self.end().put(to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let start = T::get(from);
                Self::new(start, T::get(from))
            }
        }
"#;

/// A range that an iteration has used up says so to nobody, and what its ends are then is not defined.
pub const SOURCE: &str = r#"
    mod ranges {
        use super::rt;
        use self::rt::ops::RangeInclusive;

        pub trait Inclusive {
            type End;
            fn ends(self) -> (Self::End, Self::End);
        }

        impl<T> Inclusive for RangeInclusive<T> {
            type End = T;
            fn ends(self) -> (T, T) {
                self.into_inner()
            }
        }

        impl<'a, T> Inclusive for &'a RangeInclusive<T> {
            type End = &'a T;
            fn ends(self) -> (&'a T, &'a T) {
                (self.start(), self.end())
            }
        }

        pub fn of_ends<T>((start, end): (T, T)) -> RangeInclusive<T> {
            RangeInclusive::new(start, end)
        }
    }
"#;
