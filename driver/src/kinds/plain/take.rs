//! Structs and enums of data that cross as words, and `Bound`. They may be parameters and results, also behind a `&`, and a
//! part of anything. With an object, a borrow or a value of a type parameter in it, a struct is none.

use crate::borrows;
use crate::kinds::data::{Passed, take as data_take};
use crate::kinds::rows::take::STAYS_IN_RUST;
use crate::reasons;
use crate::subset::{Collector, Field, Plain, PlainKind, Refusal, STAYS, Shape, Variant};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{AdtDef, GenericArgsRef, Ty, TyCtxt};
use rustc_span::sym;

pub const HOLDS_MORE: &str =
    "holds an object, a borrow or a value of a type parameter, which only a result can do";

/// A struct or an enum.
pub fn data<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    adt: AdtDef<'tcx>,
    args: GenericArgsRef<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    let tcx = c.tcx;
    // What has a lifetime holds a borrow somewhere, and that is no data.
    let has_lifetime = !borrows::lifetimes(tcx, ty).is_empty();
    if has_lifetime || adt.has_dtor(tcx) || adt.is_variant_list_non_exhaustive() && !c.has_all_variants(adt) {
        return None;
    }
    let (name, path) = match c.exposed_as(ty) {
        Some(exposed) => (exposed.name.to_string(), c.paths[&exposed.named()].clone()),
        None if adt.is_union() || !args.is_empty() || !c.is_nameable(adt) => return None,
        None => {
            unexposed.push(adt.did());
            Default::default()
        }
    };
    let mut variants = Vec::new();
    for variant in adt.variants() {
        if variant.is_field_list_non_exhaustive() {
            return None;
        }
        let mut fields = Vec::new();
        for field in &variant.fields {
            if !adt.is_enum() && !field.vis.is_public() {
                return None;
            }
            let shape = c.data(field.ty(tcx, args), unexposed)?;
            fields.push(Field { name: field.name.to_string(), ident: field.ident(tcx).to_string(), shape });
        }
        let path = if adt.is_enum() { format!("{path}::{}", variant.ident(tcx)) } else { path.clone() };
        variants.push(Variant { name: variant.name.to_string(), path, fields });
    }
    let kind = if adt.is_enum() { PlainKind::Enum(name) } else { PlainKind::Struct(name) };
    Some(Shape::Plain(Plain { kind, variants }))
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether Blood may know the variants of an enum that may get more: an import is built for the one version that it
    /// names, and a new one is a new library. But a value must not be one that only the standard library can name.
    pub fn has_all_variants(&self, adt: AdtDef<'tcx>) -> bool {
        reasons::is_import() && !self.has_unstable_variants(adt)
    }

    /// `ErrorKind` has some that only the standard library can name, and Blood would have no answer for a value that is one.
    /// Whoever writes a bridge can turn their features on.
    pub fn has_unstable_variants(&self, adt: AdtDef<'tcx>) -> bool {
        let is_unstable = |of| self.tcx.lookup_stability(of).is_some_and(|stability| stability.is_unstable());
        adt.variants().iter().any(|variant| is_unstable(variant.def_id))
    }
}

/// `core::ops::Bound`, where a range starts or ends. The compiler has no name of its own for it, but for the trait that
/// stands next to it.
pub fn bound_type(tcx: TyCtxt<'_>) -> Option<DefId> {
    let module = tcx.opt_parent(tcx.get_diagnostic_item(sym::RangeBounds)?)?;
    let all = tcx.module_children(module).iter().filter_map(|child| child.res.opt_def_id());
    all.into_iter().find(|item| tcx.opt_item_name(*item).is_some_and(|name| name.as_str() == "Bound"))
}

/// A `Bound`.
pub fn bound<'tcx>(
    c: &Collector<'_, 'tcx>,
    args: GenericArgsRef<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    let of = c.data(args.type_at(0), unexposed)?;
    let variant =
        |name: &str, fields| Variant { name: name.into(), path: format!("rt::ops::Bound::{name}"), fields };
    let at = || vec![Field { name: "0".into(), ident: "0".into(), shape: of.clone() }];
    let variants =
        vec![variant("Included", at()), variant("Excluded", at()), variant("Unbounded", Vec::new())];
    Some(Shape::Plain(Plain { kind: PlainKind::Bound, variants }))
}

/// Any plain value as a parameter, also a tuple or an array.
pub fn parameter<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    if shape.owns_buffer() {
        // Next to a value of Blood's, its own text or list crosses as a copy of it.
        if shape.holds_element() && shape.is_given() {
            return Ok(shape.clone());
        }
        return data_take::parameter(c, ty, ty, Passed::ByValue);
    }
    if c.plain(ty).is_none() { Err(Refusal::of(ty, HOLDS_MORE)) } else { Ok(shape.clone()) }
}

/// The parameter `&of`, where `of` is the plain value `to`.
pub fn lent_parameter<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    of: Ty<'tcx>,
    to: &Shape,
    shape: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    if to.holds_element() {
        return Ok(shape.clone());
    }
    if to.owns_buffer() {
        return data_take::parameter(c, ty, of, Passed::ByRef);
    }
    if c.plain(ty.peel_refs()).is_none() { Err(Refusal::of(ty, HOLDS_MORE)) } else { Ok(shape.clone()) }
}

/// The result `&of`, where `of` is the plain value `to`: a copy of it.
pub fn lent_result<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    of: Ty<'tcx>,
    to: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    if to.holds_element() {
        Err(Refusal::of(ty, reasons::advised(STAYS_IN_RUST)))
    } else if to.has_value() {
        Err(Refusal::of(ty, reasons::advised(crate::kinds::serde::take::LENT)))
    } else if to.owns_buffer() {
        Err(Refusal::of(ty, reasons::advised(STAYS)))
    } else {
        copied(c, ty, of)
    }
}

/// The result `&of` of what is plain or `Copy`.
pub fn copied<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, of: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    let copied = c.result(of)?;
    if copied.lent_mut().is_some() || copied.opaque().is_some_and(|o| o.drop_symbol.is_some()) {
        return Err(Refusal::of(
            ty,
            reasons::advised("holds an object or a `&mut` that stays in Rust: return a `&` of the object"),
        ));
    }
    Ok(Shape::Copied(Box::new(copied)))
}
