//! The types that stand for Blood's, as the first run of the compiler gets them.

use crate::erased::WORDS;
use crate::kinds::serde::runtime::DECLARED as DECLARED_FOR_SERDE;

/// The type that stands for Blood's, as the first run needs it: what it has, and not how. It has to be fine with
/// whatever the crate forbids. It has each trait for the one size that the driver asks about, so that an `impl` of the crate's
/// own for all sizes cannot use one without asking for it: see [`crate::erased::implements`]. Its fields are the ones of the second run, for the sizes of all types that hold one.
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
    pub struct Any<const N: usize, const P: usize>(Bits<N, P>);

    impl<const N: usize, const P: usize> rt::ops::Drop for Any<N, P> {
        fn drop(&mut self) {}
    }

    impl<const P: usize> rt::clone::Clone for Any<@WORDS@, P> {
        fn clone(&self) -> Self {
            Any(self.0)
        }
    }

    /// A value of Blood that is like a key, for a lookup: `K: Borrow<Q>`
    #[repr(transparent)]
    pub struct Asked(Bits<1, 0>);

    impl<const P: usize> rt::borrow::Borrow<Asked> for Any<@WORDS@, P>
    where
        Self: rt::cmp::Eq + rt::hash::Hash,
    {
        fn borrow(&self) -> &Asked {
            rt::unimplemented!()
        }
    }

    impl<const P: usize> rt::borrow::Borrow<Asked> for Bits<@WORDS@, P>
    where
        Self: rt::cmp::Eq + rt::hash::Hash,
    {
        fn borrow(&self) -> &Asked {
            rt::unimplemented!()
        }
    }

    impl rt::cmp::PartialEq for Asked {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    impl rt::cmp::Eq for Asked {}

    impl rt::hash::Hash for Asked {
        fn hash<H: rt::hash::Hasher>(&self, _: &mut H) {}
    }
@BOTH@}"#;

/// What both types of [`DECLARED`] have.
const DECLARED_FOR_BOTH: &str = r#"
    impl<const P: usize> rt::cmp::PartialEq for @NAME@<@WORDS@, P> {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    impl<const P: usize> rt::cmp::Eq for @NAME@<@WORDS@, P> {}

    impl<const P: usize> rt::cmp::Ord for @NAME@<@WORDS@, P> {
        fn cmp(&self, _: &Self) -> rt::cmp::Ordering {
            rt::cmp::Ordering::Equal
        }
    }

    impl<const P: usize> rt::cmp::PartialOrd for @NAME@<@WORDS@, P> {
        fn partial_cmp(&self, other: &Self) -> rt::option::Option<rt::cmp::Ordering> {
            rt::option::Option::Some(rt::cmp::Ord::cmp(self, other))
        }
    }

    impl<const P: usize> rt::hash::Hash for @NAME@<@WORDS@, P> {
        fn hash<H: rt::hash::Hasher>(&self, _: &mut H) {}
    }

    impl<const P: usize> rt::fmt::Display for @NAME@<@WORDS@, P> {
        fn fmt(&self, _: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::result::Result::Ok(())
        }
    }

    impl<const P: usize> rt::fmt::Debug for @NAME@<@WORDS@, P> {
        fn fmt(&self, _: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {
            rt::result::Result::Ok(())
        }
    }

    impl<const P: usize> rt::default::Default for @NAME@<@WORDS@, P> {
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
    DECLARED.replace("@BOTH@", &both).replace("@WORDS@", &WORDS.to_string())
}
