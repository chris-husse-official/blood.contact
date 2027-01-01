//! Which parameters take a closure.

use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;

/// Whether the type parameter number `index` of `item` stands for a closure: a bound says how to call it.
pub fn is_one(tcx: TyCtxt<'_>, item: DefId, index: u32) -> bool {
    tcx.predicates_of(item).predicates.iter().any(|(bound, _)| {
        let Some(bound) = bound.as_trait_clause() else { return false };
        tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some()
            && bound.self_ty().skip_binder().is_param(index)
    })
}
