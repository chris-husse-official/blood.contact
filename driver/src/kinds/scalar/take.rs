//! Which types cross as one word, and the few values that are no number but are laid out by nobody else: `()`, `Ordering` and
//! `Duration`. They may stand everywhere.

use super::make::UNIT;
use crate::subset::{Collector, Plain, PlainKind, Shape, Variant};
use rustc_hir::LangItem;
use rustc_middle::ty::{self, AdtDef, Ty};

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
    !matches!(
        scalar,
        "bool" | "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize" | "f32" | "f64"
    )
}

/// `()`
pub fn unit() -> Shape {
    nothing(UNIT)
}

/// `PhantomData`, which only says something to rustc: for Blood it is `()`.
pub fn phantom() -> Shape {
    nothing("rt::marker::PhantomData")
}

/// The one value of a type, as Rust writes it.
fn nothing(value: &str) -> Shape {
    let unit = Variant { name: String::new(), path: value.into(), fields: Vec::new() };
    Shape::Plain(Plain { kind: PlainKind::Unit, of: Vec::new(), is_packed: false, variants: vec![unit] })
}

/// `!`, which only a function gives. There is no value of it, so that nothing crosses: for Blood it is a `()` that never comes.
/// A closure of Blood cannot give one, since nothing keeps it from returning.
pub fn never() -> Shape {
    Shape::Plain(Plain { kind: PlainKind::Never, of: Vec::new(), is_packed: false, variants: Vec::new() })
}

pub fn ordering() -> Shape {
    let variant = |name: &str| Variant {
        name: name.into(),
        path: format!("rt::cmp::Ordering::{name}"),
        fields: Vec::new(),
    };
    let variants = ["Less", "Equal", "Greater"].map(variant).to_vec();
    Shape::Plain(Plain { kind: PlainKind::Ordering, of: Vec::new(), is_packed: false, variants })
}

impl<'tcx> Collector<'_, 'tcx> {
    pub fn is_ordering(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_lang_item(adt.did(), LangItem::OrderingEnum)
    }
}
