//! What a value of Blood can do in Rust, one row for each: a new need of a type parameter is a new row.

use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;
use rustc_span::{Symbol, sym};

/// What a value of Blood can do in Rust: the name in the view, and the traits in Rust that ask for it.
const TRAITS: [(&str, &[Known]); 10] = [
    ("clone", &[Known::Lang(LangItem::Clone)]),
    ("copy", &[Known::Lang(LangItem::Copy)]),
    ("eq", &[Known::Lang(LangItem::PartialEq), Known::Named(sym::Eq)]),
    // Blood has one trait for both, which says of a value whether it is in no order, as NaN. Only code that asks for no
    // more than `PartialOrd` learns that.
    ("partial_ord", &[Known::Lang(LangItem::PartialOrd)]),
    ("ord", &[Known::Named(sym::Ord)]),
    ("hash", &[Known::Named(sym::Hash)]),
    // Blood has one text for a value.
    ("show", &[Known::Named(sym::Display), Known::Named(sym::Debug)]),
    ("default", &[Known::Named(sym::Default)]),
    ("write", &[Known::Serde("Serialize")]),
    ("read", &[Known::Serde("Deserialize"), Known::Serde("DeserializeOwned")]),
];

enum Known {
    Lang(LangItem),
    Named(Symbol),
    /// A trait of the crate, whichever of its two halves has it.
    Serde(&'static str),
}

/// Whether the trait is one of serde's.
pub fn is_of_serde(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    matches!(tcx.crate_name(trait_.krate).as_str(), "serde" | "serde_core")
}

/// What lets Rust make a value.
pub const MADE: [&str; 2] = ["read", "default"];

/// Of parameters with a higher number Rust cannot make one: `MAKING` in `making.rs` of [`crate::kinds::element`] has room for so many.
pub const MOST_MADE: usize = 8;

impl Known {
    fn is(&self, tcx: TyCtxt<'_>, trait_: DefId) -> bool {
        match self {
            Known::Lang(item) => tcx.is_lang_item(trait_, *item),
            Known::Named(name) => tcx.is_diagnostic_item(*name, trait_),
            Known::Serde(name) => is_of_serde(tcx, trait_) && tcx.item_name(trait_).as_str() == *name,
        }
    }
}

/// What the trait is called in the view.
pub fn known(tcx: TyCtxt<'_>, trait_: DefId) -> Option<&'static str> {
    TRAITS.iter().find(|(_, traits)| traits.iter().any(|t| t.is(tcx, trait_))).map(|(name, _)| *name)
}

/// What each value brings along whatever function takes it, if its type has it. Only a function that asks for it is
/// restricted to the types that do.
pub const BROUGHT: &str = "clone";

/// What whoever has `need` has as well.
pub fn implied(need: &str) -> &'static [&'static str] {
    match need {
        "ord" => &["partial_ord", "eq"],
        "partial_ord" => &["eq"],
        _ => &[],
    }
}

/// The bound in Rust that says the same.
pub fn spelled(name: &str) -> &'static str {
    match name {
        "copy" => "Copy",
        "eq" => "PartialEq",
        "ord" => "Ord",
        "partial_ord" => "PartialOrd",
        "hash" => "Hash",
        "show" => "Display",
        "default" => "Default",
        "write" => "Serialize",
        "read" => "DeserializeOwned",
        _ => "Clone",
    }
}
