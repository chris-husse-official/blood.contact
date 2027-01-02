//! Values of the standard library that Blood has a type of its own for, or a number.

pub mod addresses;
pub mod lent_lists;
pub mod never;
pub mod nonzero;
pub mod numbers;
pub mod pointers;
pub mod ranges;
pub mod system_texts;
pub mod times;

/// A type in every place where a number may stand.
macro_rules! everywhere {
    ($ty:ty: $own:ident $maybe:ident $pair:ident $all:ident $lent:ident $asked:ident $kept:ident $awaited:ident $holder:ident $held:ident $($changed:ident)?) => {
        #[cfg_attr(blood, blood::visible)]
        pub fn $own(x: $ty) -> $ty {
            x
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $maybe(x: Option<$ty>) -> Option<$ty> {
            x
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $pair(x: ($ty, u8), three: [$ty; 3]) -> (u8, $ty, [$ty; 3]) {
            (x.1, x.0, three)
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $all(all: Vec<$ty>) -> Vec<$ty> {
            all
        }

        /// A borrow is one of a copy, and a slice is a list of its own.
        #[cfg_attr(blood, blood::visible)]
        pub fn $lent(x: &$ty, all: &[$ty]) -> Vec<$ty> {
            all.iter().chain([x]).cloned().collect()
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $asked(x: $ty, ask: impl Fn($ty) -> $ty, maybe: impl Fn(Option<$ty>) -> Option<$ty>) -> Option<$ty> {
            maybe(Some(ask(x)))
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $kept(x: $ty, ask: Box<dyn FnMut($ty) -> Result<$ty, $ty> + Send>) -> Result<$ty, $ty> {
            let mut ask = ask;
            ask(x)
        }

        $(
        #[cfg_attr(blood, blood::visible)]
        pub fn $changed(x: $ty, change: impl FnOnce(&mut $ty)) -> $ty {
            let mut x = x;
            change(&mut x);
            x
        }
        )?

        #[cfg_attr(blood, blood::visible)]
        pub async fn $awaited(x: $ty) -> $ty {
            x
        }

        /// Next to a list, it is in a stream.
        #[cfg_attr(blood, blood::visible)]
        #[derive(Clone, Debug, PartialEq)]
        pub struct $holder {
            pub one: $ty,
            pub some: Option<$ty>,
            pub all: Vec<$ty>,
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $held(x: $holder) -> $holder {
            x
        }
    };
}
use everywhere;
