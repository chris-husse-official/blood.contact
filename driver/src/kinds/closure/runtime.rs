//! Rust source that is pasted into the crate for all closures.

use crate::kinds::{closure_kept, closure_lent};
use std::sync::LazyLock;

/// That of the two kinds as well.
pub static SOURCE: LazyLock<String> =
    LazyLock::new(|| [closure_lent::runtime::SOURCE, ADDRESS, closure_kept::runtime::SOURCE, closure_kept::pointed::SOURCE, GIVEN, ENDS].concat());

const ADDRESS: &str = r#"
    #[inline(always)]
    fn address<T>(place: &mut rt::mem::MaybeUninit<T>) -> u64 {
        place.as_mut_ptr() as usize as u64
    }
"#;

/// For an `Option` of a closure.
const GIVEN: &str = r#"
    #[inline(always)]
    fn given<F>(is: u64, closure: F) -> rt::option::Option<F> {
        if is != 0 { rt::option::Option::Some(closure) } else { rt::option::Option::None }
    }
"#;

/// The ends of a call that has no value.
const ENDS: &str = r#"
    #[cold]
    #[inline(never)]
    fn no_answer() -> ! {
        rt::panic!("a closure from Blood has ended without a value")
    }

    /// Blood has stopped while it had a value of Rust's out to change it. Whoever drops that now drops what is gone.
    #[cold]
    #[inline(never)]
    fn emptied() -> ! {
        rt::eprintln!("a closure from Blood has ended without the value that it was to change");
        rt::process::abort()
    }

    #[cold]
    #[inline(never)]
    fn unfit() -> ! {
        rt::panic!("a closure from Blood gave a value that Rust does not have")
    }
"#;
