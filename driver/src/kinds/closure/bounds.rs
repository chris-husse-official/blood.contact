//! The type parameters of a function that stand for closures, and what their bounds say.

use crate::generic;
use crate::kinds::closure_kept::Kept;
use crate::reasons;
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, GenericArgsRef, Ty, TyCtxt};

/// The type parameters of a function that stand for closures.
#[derive(Default)]
pub struct Bounds<'tcx> {
    /// By their number.
    known: Vec<(u32, Bound<'tcx>)>,
}

/// What a bound such as `Fn(A) -> R` says.
#[derive(Clone, Copy)]
pub struct Bound<'tcx> {
    pub kind: ClosureKind,
    pub kept: Option<Kept>,
    pub is_copied: bool,
    /// A tuple.
    pub parameters: Ty<'tcx>,
    pub result: Ty<'tcx>,
}

impl<'tcx> Bounds<'tcx> {
    /// Every type that crosses when one of the closures is called.
    pub fn types(&self) -> impl Iterator<Item = Ty<'tcx>> {
        self.known.iter().flat_map(|(_, bound)| [bound.parameters, bound.result])
    }

    /// What the closures give to Rust.
    pub fn results(&self) -> impl Iterator<Item = Ty<'tcx>> {
        self.known.iter().map(|(_, bound)| bound.result)
    }

    pub fn has(&self, index: u32) -> bool {
        self.known.iter().any(|(i, _)| *i == index)
    }

    /// What the bounds say of the type, if it stands for a closure.
    pub fn of(&self, ty: Ty<'tcx>) -> Option<Bound<'tcx>> {
        let index = parameter(ty)?;
        self.known.iter().find(|(i, _)| *i == index).map(|(_, bound)| *bound)
    }

    /// Whether the type stands for a closure that Rust gets for the time of the call only.
    pub fn is_lent(&self, ty: Ty<'tcx>) -> bool {
        self.of(ty).is_some_and(|bound| bound.kept.is_none())
    }

    /// The bounds of the function without those that say what its closures are.
    pub fn without(&self, bounds: Vec<ty::Clause<'tcx>>) -> Vec<ty::Clause<'tcx>> {
        let is_other = |bound: &ty::Clause<'tcx>| {
            let of = match bound.kind().skip_binder() {
                ty::ClauseKind::Trait(bound) => bound.self_ty(),
                ty::ClauseKind::Projection(bound) => bound.projection_term.self_ty(),
                // What Rust keeps holds no borrow, so it lives as long as anything.
                ty::ClauseKind::TypeOutlives(bound) => bound.0,
                _ => return true,
            };
            !parameter(of).is_some_and(|index| self.has(index))
        };
        bounds.into_iter().filter(is_other).collect()
    }
}

pub(super) fn parameter(ty: Ty<'_>) -> Option<u32> {
    match ty.kind() {
        ty::Param(parameter) => Some(parameter.index),
        _ => None,
    }
}

/// Whether the type parameter number `index` of `item` stands for a closure: a bound says how to call it.
pub fn is_one(tcx: TyCtxt<'_>, item: DefId, index: u32) -> bool {
    tcx.predicates_of(item).predicates.iter().any(|(bound, _)| {
        let Some(bound) = bound.as_trait_clause() else { return false };
        tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some()
            && bound.self_ty().skip_binder().is_param(index)
    })
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Which type parameters of `item` stand for closures.
    pub fn closure_bounds(&self, item: DefId, args: GenericArgsRef<'tcx>) -> Result<Bounds<'tcx>, String> {
        let tcx = self.tcx;
        let own = &tcx.generics_of(item).own_params;
        let own: Vec<_> =
            own.iter().filter(|p| !matches!(p.kind, ty::GenericParamDefKind::Lifetime)).collect();
        let bounds: Vec<_> =
            tcx.predicates_of(item).instantiate_own(tcx, args).map(|(bound, _)| bound).collect();
        let mut found = Vec::new();
        for generic in &own {
            let index = generic.index;
            let of = |ty: Ty<'tcx>| parameter(ty) == Some(index);
            let traits = || {
                bounds.iter().filter_map(|b| b.as_trait_clause()).filter(|b| of(b.self_ty().skip_binder()))
            };
            let call = traits().find_map(|b| Some((tcx.fn_trait_kind_from_def_id(b.def_id())?, b)));
            let Some((kind, call)) = call else { continue };
            let name = generic.name;
            let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
            if inputs.iter().filter(|ty| of(ty.peel_refs())).count() > 1 {
                let why = format!(
                    "`{name}` is the type of several closures, and each of Blood's has one of its own: give each \
                     parameter a type parameter of its own"
                );
                return Err(reasons::advised(&why).into());
            }
            if !inputs.iter().flat_map(|ty| ty.walk()).any(|part| part.as_type().is_some_and(of)) {
                let why = format!("`{name}` is a closure that no parameter takes, so Blood cannot say which: leave it out");
                return Err(reasons::advised(&why).into());
            }
            for bound in traits() {
                let is_auto = tcx.trait_is_auto(bound.def_id());
                let is_harmless = is_auto
                    || tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some()
                    || [
                        LangItem::Sized,
                        LangItem::MetaSized,
                        LangItem::PointeeSized,
                        LangItem::Clone,
                        LangItem::Copy,
                    ]
                    .iter()
                    .any(|item| tcx.is_lang_item(bound.def_id(), *item));
                if !is_harmless {
                    let of = tcx.def_path_str(bound.def_id());
                    return Err(format!("`{name}` is a closure that is `{of}`, too, which Blood's are not"));
                }
            }
            let has = |item| traits().any(|bound| tcx.is_lang_item(bound.def_id(), item));
            // Bounds that say so in passing, such as `Option<F>: Clone`, are refused with all others.
            let is_copied = has(LangItem::Clone) || has(LangItem::Copy);
            let traits: Vec<_> = traits().map(|bound| bound.def_id()).collect();
            let has_lifetime = bounds.iter().any(|bound| match bound.kind().skip_binder() {
                ty::ClauseKind::TypeOutlives(ty::OutlivesPredicate(ty, _)) => of(ty),
                _ => false,
            });
            let kept = self.kept_by_bounds(name, kind, &traits, has_lifetime)?;
            let result = bounds.iter().filter_map(|b| b.as_projection_clause()).find(|b| {
                of(b.skip_binder().projection_term.self_ty())
                    && tcx.is_lang_item(b.item_def_id(), LangItem::FnOnceOutput)
            });
            let parameters = call.map_bound(|call| call.trait_ref.args.type_at(1));
            let result = result.and_then(|b| b.map_bound(|b| b.term.as_type()).transpose());
            let Some(result) = result else {
                let why = format!("`{name}` is a closure that may give anything: say what, as in `Fn() -> u64`");
                return Err(reasons::advised(&why).into());
            };
            found.push((index, Bound { is_copied, ..self.bound(item, (kind, kept), parameters, result) }));
        }
        Ok(Bounds { known: found })
    }

    /// A closure with these types, free of the lifetimes that it has for each call.
    pub fn bound(
        &self,
        item: DefId,
        (kind, kept): (ClosureKind, Option<Kept>),
        parameters: ty::Binder<'tcx, Ty<'tcx>>,
        result: ty::Binder<'tcx, Ty<'tcx>>,
    ) -> Bound<'tcx> {
        let tcx = self.tcx;
        let freed = |ty| generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, ty));
        Bound { kind, kept, is_copied: false, parameters: freed(parameters), result: freed(result) }
    }
}
