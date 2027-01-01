//! The types that stand for Blood's, as the first run of the compiler gets them.

use crate::kinds::serde::runtime::DECLARED as DECLARED_FOR_SERDE;

/// The type that stands for Blood's, as the first run needs it: what it has, and not how. It has to be fine with
/// whatever the crate forbids. Its fields are the ones of the second run, for the sizes of all types that hold one.
const DECLARED: &str = r#"/// Added for Blood
pub mod __blood_any {
    extern crate std as rt;

    type Glue = unsafe extern "C" fn(operation: u64, a: u64, b: u64, captured: *const ()) -> u64;

    /// Any value of Blood that can be copied bit by bit
    #[repr(C)]
    pub struct Bits<const N: usize, const P: usize> {
        glue: Glue,
        words: [rt::mem::MaybeUninit<u64>; N],
    }

    impl<const N: usize, const P: usize> rt::marker::Copy for Bits<N, P> {}

    impl<const N: usize, const P: usize> rt::clone::Clone for Bits<N, P> {
        fn clone(&self) -> Self {
            *self
        }
    }

    /// Any value of Blood
    #[repr(transparent)]
    pub struct Any<const N: usize, const P: usize>(pub Bits<N, P>);

    impl<const N: usize, const P: usize> rt::ops::Drop for Any<N, P> {
        fn drop(&mut self) {}
    }

    impl<const N: usize, const P: usize> rt::clone::Clone for Any<N, P> {
        fn clone(&self) -> Self {
            Any(self.0)
        }
    }
@BOTH@}"#;

/// What both types of [`DECLARED`] have.
const DECLARED_FOR_BOTH: &str = r#"
    impl<const N: usize, const P: usize> rt::cmp::PartialEq for @NAME@<N, P> {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::Eq for @NAME@<N, P> {}

    impl<const N: usize, const P: usize> rt::cmp::Ord for @NAME@<N, P> {
        fn cmp(&self, _: &Self) -> rt::cmp::Ordering {
            rt::cmp::Ordering::Equal
        }
    }

    impl<const N: usize, const P: usize> rt::cmp::PartialOrd for @NAME@<N, P> {
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::option::Option::Some(rt::cmp::Ord::cmp(self, other))
        }
    }

    impl<const N: usize, const P: usize> rt::hash::Hash for @NAME@<N, P> {
        fn hash<H: rt::hash::Hasher>(&self, _: &mut H) {}
    }

    impl<const N: usize, const P: usize> rt::fmt::Display for @NAME@<N, P> {
        fn fmt(&self, _: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::result::Result::Ok(())
        }
    }

    impl<const N: usize, const P: usize> rt::fmt::Debug for @NAME@<N, P> {
        fn fmt(&self, _: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::result::Result::Ok(())
        }
    }

    impl<const N: usize, const P: usize> rt::default::Default for @NAME@<N, P> {
        fn default() -> Self {
            rt::unimplemented!()
        }
    }
"#;

/// The module for the first run.
pub fn declared(has_serde: bool) -> String {
    let mut both = String::new();
    if has_serde {
        both += "\n    extern crate __blood_serde as serde;\n";
    }
    for name in ["Any", "Bits"] {
        both += &DECLARED_FOR_BOTH.replace("@NAME@", name);
        if has_serde {
            both += &DECLARED_FOR_SERDE.replace("@NAME@", name).replace("serde::", "self::serde::");
        }
    }
    DECLARED.replace("@BOTH@", &both)
}
