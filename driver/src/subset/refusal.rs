//! Why a type cannot cross, in words that several kinds share. Those that an import says in another way are in [`crate::reasons`].

use rustc_middle::ty::Ty;
use std::borrow::Cow;

/// Why a type cannot cross. Printed only when it is reported: rustc wants short type names in errors only.
pub struct Refusal<'tcx> {
    pub ty: Ty<'tcx>,
    pub why: Cow<'static, str>,
}

pub const NOT_LISTED: &str = "not in the list of `blood::expose`";

pub const UNSUPPORTED: &str = "cannot cross to Blood";

pub const CHANGES_A_COPY: &str =
    "would change a copy: only objects, texts, values of a type parameter, and data without objects, borrows and such values in it can be changed in place";

pub const STAYS: &str = "owns a text or a list that stays in Rust: return its parts, or a copy of it";

/// How a generic type is exposed.
pub const EXAMPLE: &str = "`#[blood::expose] pub type Name = Type<u8>;`";

impl<'tcx> Refusal<'tcx> {
    pub fn of(ty: Ty<'tcx>, why: impl Into<Cow<'static, str>>) -> Self {
        Refusal { ty, why: why.into() }
    }

    /// The refusal of `whole`, which has this type in it.
    pub fn in_whole(self, whole: Ty<'tcx>) -> Self {
        let Refusal { ty: part, why } = self;
        Refusal::of(whole, format!("{UNSUPPORTED}: it holds a `{part}`, which {why}"))
    }
}
