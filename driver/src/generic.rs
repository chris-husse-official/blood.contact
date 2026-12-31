//! A generic type whose parameters a `pub type` gives: which `impl`s it has, and what the parameters of each stand
//! for.

use crate::marks::ExposedType;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{
    self, GenericArgs, GenericArgsRef, ParamEnv, Region, Ty, TyCtxt, TypingEnv, TypingMode,
};
use rustc_span::DUMMY_SP;
use rustc_trait_selection::regions::InferCtxtRegionExt;
use rustc_trait_selection::traits::{self, ObligationCause, ObligationCtxt};

pub const FOR_SOME: &str = "its `impl` holds for some lifetimes only";

/// What `method` calls its parameters and those of its `impl`, for the type `t`. `None`: the `impl` is for the type
/// with other parameters. Refused if it depends on the lifetimes: Blood could not hold the caller to that.
///
/// The lifetimes of the `pub type` become parameters of `method`, like those that it has itself.
pub fn arguments<'tcx>(
    tcx: TyCtxt<'tcx>,
    t: &ExposedType,
    method: DefId,
) -> Option<Result<GenericArgsRef<'tcx>, String>> {
    let Some(alias) = t.alias else { return Some(Ok(GenericArgs::identity_for_item(tcx, method))) };
    let lifetime = |of: DefId| Region::new_late_param(tcx, method, ty::LateParamRegionKind::Named(of)).into();
    let ty =
        tcx.type_of(alias).instantiate(tcx, GenericArgs::for_item(tcx, alias, |p, _| lifetime(p.def_id)));
    Some(of_impl(tcx, tcx.parent(method), ty)?.map(|of_impl| {
        GenericArgs::for_item(tcx, method, |p, _| match of_impl.get(p.index as usize) {
            Some(known) => *known,
            None => lifetime(p.def_id),
        })
    }))
}

/// The parameters with which the `impl` is one for `ty`. All types in the trait that it implements have to be `ty`.
fn of_impl<'tcx>(tcx: TyCtxt<'tcx>, of: DefId, ty: Ty<'tcx>) -> Option<Result<GenericArgsRef<'tcx>, String>> {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(without_bounds());
    let ocx = ObligationCtxt::new(&infcx);
    let cause = ObligationCause::dummy();
    let args = infcx.fresh_args_for_item(DUMMY_SP, of);
    let named: Vec<Ty<'tcx>> = match tcx.impl_opt_trait_ref(of) {
        Some(of_trait) => of_trait.instantiate(tcx, args).args.types().collect(),
        None => vec![tcx.type_of(of).instantiate(tcx, args)],
    };
    for named in named {
        let named = ocx.normalize(&cause, env, named);
        ocx.eq(&cause, env, named, ty).ok()?;
    }
    let bounds = ocx.normalize(&cause, env, tcx.predicates_of(of).instantiate(tcx, args));
    ocx.register_obligations(traits::predicates_for_generics(|_, _| cause.clone(), env, bounds));
    if !ocx.evaluate_obligations_error_on_ambiguity().is_empty() {
        return None;
    }
    if !infcx.resolve_regions(CRATE_DEF_ID, env, []).is_empty() {
        return Some(Err(FOR_SOME.into()));
    }
    Some(infcx.fully_resolve(args).map_err(|_| "its `impl` leaves a parameter open".into()))
}

/// For types without parameters. The bounds of a `pub type` are not checked where it is written, so nothing may
/// rely on them.
pub fn without_bounds<'tcx>() -> TypingEnv<'tcx> {
    TypingEnv { typing_mode: TypingMode::non_body_analysis(), param_env: ParamEnv::empty() }
}
