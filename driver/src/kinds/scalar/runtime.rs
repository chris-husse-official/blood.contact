//! What is pasted into the crate.

/// In a stream: see [`crate::parcel`].
pub const STREAM: &str = r#"
        macro_rules! numbers {
            ($($number:ident: $word:ident => $value:expr, $to:ident => $block:expr;)*) => {$(
                impl Data for $number {
                    #[inline]
                    fn put(&self, to: &mut Parcel) {
                        let $to = *self;
                        to.word($block);
                    }
                    #[inline]
                    fn get(from: &mut Reader<'_>) -> Self {
                        let $word = from.word();
                        $value
                    }
                    fn put_all(list: &[Self], to: &mut Parcel) {
                        to.block(list);
                    }
                    fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                        from.block()
                    }
                    unsafe fn is_valid(_: *const Self) -> bool {
                        true
                    }
                }
            )*};
        }
        numbers! {
            u8: w => w as u8, x => x as u64;
            u16: w => w as u16, x => x as u64;
            u32: w => w as u32, x => x as u64;
            u64: w => w, x => x;
            i8: w => w as i8, x => x as u64;
            i16: w => w as i16, x => x as u64;
            i32: w => w as i32, x => x as u64;
            i64: w => w as i64, x => x as u64;
            f32: w => f32::from_bits(w as u32), x => x.to_bits() as u64;
            f64: w => f64::from_bits(w), x => x.to_bits();
        }

        macro_rules! sizes {
            ($($size:ident, $wide:ident;)*) => {$(
                impl Data for $size {
                    #[inline]
                    fn put(&self, to: &mut Parcel) {
                        to.word(*self as u64);
                    }
                    #[inline]
                    fn get(from: &mut Reader<'_>) -> Self {
                        match <$size>::try_from(from.word() as $wide) {
                            Ok(size) => size,
                            Err(_) => rt::panic!("a number from Blood does not fit this target"),
                        }
                    }
                    #[cfg(target_pointer_width = "64")]
                    fn put_all(list: &[Self], to: &mut Parcel) {
                        to.block(list);
                    }
                    #[cfg(target_pointer_width = "64")]
                    fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                        from.block()
                    }
                    unsafe fn is_valid(_: *const Self) -> bool {
                        true
                    }
                }
            )*};
        }
        sizes! { usize, u64; isize, i64; }

        impl Data for bool {
            fn put(&self, to: &mut Parcel) {
                to.word(*self as u64);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.word() != 0
            }
            fn put_all(list: &[Self], to: &mut Parcel) {
                to.block(list);
            }
            fn get_all(from: &mut Reader<'_>) -> Vec<Self> {
                from.block()
            }
            unsafe fn is_valid(bytes: *const Self) -> bool {
                unsafe { bytes.cast::<u8>().read() < 2 }
            }
        }

        impl Data for char {
            fn put(&self, to: &mut Parcel) {
                to.word(*self as u64);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                match char::from_u32(from.word() as u32) {
                    Some(c) => c,
                    None => rt::panic!("a number from Blood is no `char`"),
                }
            }
        }

        impl Data for rt::cmp::Ordering {
            fn put(&self, to: &mut Parcel) {
                to.word(match self {
                    rt::cmp::Ordering::Less => 0,
                    rt::cmp::Ordering::Equal => 1,
                    rt::cmp::Ordering::Greater => 2,
                });
            }
            fn get(from: &mut Reader<'_>) -> Self {
                match from.word() {
                    0 => rt::cmp::Ordering::Less,
                    1 => rt::cmp::Ordering::Equal,
                    _ => rt::cmp::Ordering::Greater,
                }
            }
        }

        impl Data for () {
            fn put(&self, _: &mut Parcel) {}
            fn get(_: &mut Reader<'_>) -> Self {}
        }

        impl<T: ?Sized> Data for rt::marker::PhantomData<T> {
            fn put(&self, _: &mut Parcel) {}
            fn get(_: &mut Reader<'_>) -> Self {
                rt::marker::PhantomData
            }
        }
"#;
