//! Why a type cannot cross, in words that several kinds share.

use rustc_middle::ty::Ty;
use rustc_span::Symbol;
use std::borrow::Cow;

/// Why a type cannot cross. Printed only when it is reported: rustc wants short type names in errors only.
pub struct Refusal<'tcx> {
    pub ty: Ty<'tcx>,
    pub why: Cow<'static, str>,
}

/// For a type parameter that is not one of the container.
pub const NOT_FILLED: &str =
    "generic: pick its types in the mark, `with = [..]`, or expose it through a free function";

pub const NOT_LISTED: &str = "not in the list of `blood::expose`";

pub const UNSUPPORTED: &str = "cannot cross to Blood";

pub const CHANGES_A_COPY: &str =
    "would change a copy: only objects, texts and lists of numbers can be changed in place";

pub const STAYS: &str = "owns a text or a list that stays in Rust: return its parts, or a copy of it";

pub const NAMELESS: &str = "has no name, and Blood needs one:";

/// How a generic type is exposed.
pub const EXAMPLE: &str = "`#[blood::expose] pub type Name = Type<u8>;`";

pub const GENERIC: &str =
    "is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub type`";

pub const CLOSURE_OF_VALUES: &str = "is a closure of Rust's that gets or gives a value of a type parameter, and Blood can only call \
                                 those for types of Rust: write a `pub type` for one type";

/// For a container `name` of any values where the values are `Copy`, or the other way round.
pub fn other_copies(name: Symbol) -> String {
    format!(
        "is `{name}` but for the bound `Copy`, and values with it are of another type in Rust: ask for it both in \
         `pub type {name}<T: Copy>` and here, or in neither"
    )
}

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
