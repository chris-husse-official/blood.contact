//! What a value of Blood can do in Rust, one row for each: a new need of a type parameter is a new row.

use crate::kinds::own_trait::{self, NEED};
use crate::reasons;
use rustc_hir::LangItem;
use rustc_hir::def_id::{CrateNum, DefId};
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

/// Whether the trait is one of serde's that a value of Blood can have.
pub fn is_of_serde(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    is_serde(tcx, trait_.krate) && !is_of_bare_serde(tcx, trait_)
}

fn is_serde(tcx: TyCtxt<'_>, krate: CrateNum) -> bool {
    matches!(tcx.crate_name(krate).as_str(), "serde" | "serde_core")
}

/// Whether the trait is one of a serde that `serde_bridge.rs` cannot use. Only an import leaves out what asks for it: whoever
/// writes a bridge can give serde the feature, and the compiler's error says what is missing.
pub fn is_of_bare_serde(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    reasons::is_import() && is_serde(tcx, trait_.krate) && !has_texts(tcx, trait_.krate)
}

/// Whether this serde has its feature `alloc` or `std`. Only then does its `Visitor` take a `String`.
pub fn has_texts(tcx: TyCtxt<'_>, serde: CrateNum) -> bool {
    let mut visitors = tcx.traits(serde).iter().filter(|of| tcx.item_name(**of).as_str() == "Visitor");
    visitors.any(|of| {
        let methods = tcx.associated_items(*of).in_definition_order();
        methods.filter_map(|method| method.opt_name()).any(|name| name.as_str() == "visit_string")
    })
}

/// Whether Rust can make a value with this need, or ask its type something without one: then a call has to say which type it is.
pub fn is_made_by(need: &str) -> bool {
    ["read", "default", GIVEN].contains(&need) || own_trait::take::asks_without_value(need)
}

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
    let row = TRAITS.iter().find(|(_, traits)| traits.iter().any(|t| t.is(tcx, trait_)));
    row.map(|(name, _)| *name).or_else(|| own_trait::take::name(tcx, trait_))
}

/// What each value brings along whatever function takes it, if its type has it. Only a function that asks for it is
/// restricted to the types that do.
pub const BROUGHT: &str = "clone";

/// Beside the needs of a parameter: some are from an `impl` of the crate's own for values of Blood. A number of Rust's has the
/// trait in its own way, or not at all, so none stands for itself there, as `exact` says.
pub const OWN_IMPL: &str = "own impl";

/// Beside the needs of a parameter: a trait that Blood implements gives values of it, and nothing comes with them that would know them.
pub const GIVEN: &str = "given";

/// What whoever has `need` has as well.
pub fn implied(need: &str) -> &'static [&'static str] {
    match need {
        "ord" => &["partial_ord", "eq"],
        "partial_ord" => &["eq"],
        _ => &[],
    }
}

/// The bound in Rust that says the same.
pub fn spelled(name: &'static str) -> &'static str {
    if let Some(own) = name.strip_prefix(NEED) {
        return own;
    }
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
