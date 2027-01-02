//! Which types cross as one word, and the few values that are no number but are laid out by nobody else: `()`, `Ordering` and
//! `Duration`. They may stand everywhere but behind a `&mut`; only data of any size holds no `Ordering`.

use crate::kinds::data::{Data, NotData};
use crate::reasons;
use crate::subset::{Collector, Plain, PlainKind, Shape, Variant};
use rustc_hir::LangItem;
use rustc_middle::ty::{self, AdtDef, Ty};
use rustc_span::Symbol;

/// The name of a type that crosses as one word.
pub fn scalar(ty: Ty<'_>) -> Option<&'static str> {
    match *ty.kind() {
        ty::Bool => Some("bool"),
        ty::Int(int) if int != ty::IntTy::I128 => Some(int.name_str()),
        ty::Uint(uint) if uint != ty::UintTy::U128 => Some(uint.name_str()),
        ty::Float(float @ (ty::FloatTy::F32 | ty::FloatTy::F64)) => Some(float.name_str()),
        _ => None,
    }
}

/// Whether a value of this scalar is not in Blood's memory what it is in Rust's.
pub fn is_loose(scalar: &str) -> bool {
    matches!(scalar, "char" | "duration")
}

/// `()`
pub fn unit() -> Shape {
    let unit = Variant { name: String::new(), path: "()".into(), fields: Vec::new() };
    Shape::Plain(Plain { kind: PlainKind::Unit, variants: vec![unit] })
}

pub fn ordering() -> Shape {
    let variant = |name: &str| Variant {
        name: name.into(),
        path: format!("rt::cmp::Ordering::{name}"),
        fields: Vec::new(),
    };
    let variants = ["Less", "Equal", "Greater"].map(variant).to_vec();
    Shape::Plain(Plain { kind: PlainKind::Ordering, variants })
}

/// An `Ordering` inside of data of any size.
pub fn look_ordering(ty: Ty<'_>) -> Result<Data, NotData<'_>> {
    Err(NotData::of(
        ty,
        reasons::advised("crosses alone, in an `Option` or in a tuple: use an enum of the crate's own, or a number"),
    ))
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether it is the `Duration` of the standard library, and the crate says nothing else about that.
    pub fn is_duration(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(Symbol::intern("Duration"), adt.did())
            && self.exposed(adt.did()).is_none()
            && self.stand_in(self.tcx.type_of(adt.did()).instantiate_identity()).is_none()
    }

    pub fn is_ordering(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_lang_item(adt.did(), LangItem::OrderingEnum)
    }
}
