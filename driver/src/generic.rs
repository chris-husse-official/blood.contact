//! Which `impl`s a type has: whether one holds for every lifetime, and, if a `pub type` gives the type its parameters,
//! what the parameters of each `impl` stand for.

use crate::erased;
use crate::kinds::own_trait;
use crate::marks::ExposedType;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::{RegionVariableOrigin, TyCtxtInferExt};
use rustc_middle::ty::{
    self, GenericArg, GenericArgs, GenericArgsRef, Mutability, ParamEnv, Predicate, Region, TraitRef, Ty, TyCtxt,
    TypeFoldable, TypeVisitableExt, TypingEnv, TypingMode, Upcast, UpcastFrom,
};
use rustc_middle::util::Providers;
use rustc_span::DUMMY_SP;
use rustc_trait_selection::regions::InferCtxtRegionExt;
use rustc_trait_selection::traits::query::evaluate_obligation::InferCtxtExt;
use rustc_trait_selection::traits::{self, Obligation, ObligationCause, ObligationCtxt};
use std::collections::HashSet;

/// Whether `ty` has the trait whatever the lifetimes in it are. Every question about a trait goes through here: with
/// its lifetimes erased, as code generation sees it, a type also has what an `impl` gives to `T<'static>` or to
/// `T<'a, 'a>` alone. Such an `impl` can keep what the value borrows, and Blood would call it for any value.
///
/// If the trait has type parameters, as `PartialEq` has, all of them are `ty`.
pub fn implements<'tcx>(tcx: TyCtxt<'tcx>, env: TypingEnv<'tcx>, trait_: DefId, ty: Ty<'tcx>) -> bool {
    let args = GenericArgs::for_item(tcx, trait_, |_, _| ty.into());
    holds(tcx, env, TraitRef::new_from_args(tcx, trait_, args))
}

/// The same for a trait that has arguments of its own.
pub fn holds<'tcx>(
    tcx: TyCtxt<'tcx>,
    env: TypingEnv<'tcx>,
    bound: impl Upcast<TyCtxt<'tcx>, Predicate<'tcx>>,
) -> bool {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(env);
    let bound = Obligation::new(tcx, ObligationCause::dummy(), env, bound);
    // An answer that needs infinitely many steps is an error of the build in the check below, and "no" in this one.
    if !infcx.evaluate_obligation(&bound).is_ok_and(|said| said.may_apply()) {
        return false;
    }
    let ocx = ObligationCtxt::new(&infcx);
    ocx.register_obligation(bound);
    ocx.evaluate_obligations_error_on_ambiguity().is_empty()
        && ocx.resolve_regions(CRATE_DEF_ID, env, []).is_empty()
}

/// Whether the type `t` has the trait at all, for some parameters and lifetimes of both.
pub fn holds_for_some(tcx: TyCtxt<'_>, t: &ExposedType, trait_: DefId) -> bool {
    may_hold(tcx, t, trait_, None)
}

/// The same for a borrow of it.
pub fn holds_for_some_borrow(tcx: TyCtxt<'_>, t: &ExposedType, trait_: DefId) -> bool {
    [Mutability::Not, Mutability::Mut].into_iter().any(|by| may_hold(tcx, t, trait_, Some(by)))
}

fn may_hold(tcx: TyCtxt<'_>, t: &ExposedType, trait_: DefId, by: Option<Mutability>) -> bool {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(without_bounds(tcx));
    let of_type = infcx.fresh_args_for_item(DUMMY_SP, t.named());
    let ty = tcx.type_of(t.named()).instantiate(tcx, of_type);
    let ty = by.map_or(ty, |by| Ty::new_ref(tcx, infcx.next_region_var(RegionVariableOrigin::Misc(DUMMY_SP)), ty, by));
    let args = GenericArgs::for_item(tcx, trait_, |p, _| match p.index {
        0 => ty.into(),
        _ => infcx.var_for_def(DUMMY_SP, p),
    });
    let bound = Obligation::new(tcx, ObligationCause::dummy(), env, TraitRef::new_from_args(tcx, trait_, args));
    infcx.evaluate_obligation(&bound).is_ok_and(|said| said.may_apply())
}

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
    let lifetime = |of: DefId| -> GenericArg<'tcx> { Region::new_late_param(tcx, method, ty::LateParamRegionKind::Named(of)).into() };
    let of_alias = erased::arguments(tcx, alias, |_| erased::WORDS, |p| lifetime(p.def_id));
    let ty = tcx.type_of(alias).instantiate(tcx, of_alias);
    // A trait can be there for the pointer itself.
    let is_own = tcx.impl_opt_trait_ref(tcx.parent(method)).is_none();
    arguments_for(tcx, method, if is_own { t.behind(ty) } else { ty })
}

/// The same for a type that is written with the lifetimes of `method`.
pub fn arguments_for<'tcx>(
    tcx: TyCtxt<'tcx>,
    method: DefId,
    ty: Ty<'tcx>,
) -> Option<Result<GenericArgsRef<'tcx>, String>> {
    let lifetime = |of: DefId| Region::new_late_param(tcx, method, ty::LateParamRegionKind::Named(of)).into();
    Some(of_impl(tcx, tcx.parent(method), ty, lifetime)?.map(|of_impl| {
        GenericArgs::for_item(tcx, method, |p, _| match of_impl.get(p.index as usize) {
            Some(known) => *known,
            None if matches!(p.kind, ty::GenericParamDefKind::Lifetime) => lifetime(p.def_id),
            None => tcx.mk_param_from_def(p),
        })
    }))
}

/// The parameters with which the `impl` is one for `ty`. All types in the trait that it implements have to be `ty`.
///
/// An `impl<'a, K: 'a> Map<K>` can have a lifetime that its type does not. That is one of the method, which gets it from
/// `lifetime`.
fn of_impl<'tcx>(
    tcx: TyCtxt<'tcx>,
    of: DefId,
    ty: Ty<'tcx>,
    lifetime: impl Fn(DefId) -> GenericArg<'tcx>,
) -> Option<Result<GenericArgsRef<'tcx>, String>> {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(without_bounds(tcx));
    let ocx = ObligationCtxt::new(&infcx);
    let cause = ObligationCause::dummy();
    let named: Vec<Ty<'tcx>> = match tcx.impl_opt_trait_ref(of) {
        Some(of_trait) => of_trait.instantiate_identity().args.types().collect(),
        None => vec![tcx.type_of(of).instantiate_identity()],
    };
    let mut in_type = HashSet::new();
    named.iter().for_each(|ty| tcx.for_each_free_region(ty, |r| _ = in_type.insert(r)));
    let fresh = infcx.fresh_args_for_item(DUMMY_SP, of);
    let args = GenericArgs::for_item(tcx, of, |p, _| match tcx.mk_param_from_def(p).as_region() {
        Some(own) if !in_type.contains(&own) => lifetime(p.def_id),
        _ => fresh[p.index as usize],
    });
    for named in named {
        let named = ty::EarlyBinder::bind(named).instantiate(tcx, args);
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
/// rely on them. A value of Blood has the traits that Blood implements: the wrappers bring the `impl`s, in the second run.
pub fn without_bounds(tcx: TyCtxt<'_>) -> TypingEnv<'_> {
    TypingEnv { typing_mode: TypingMode::non_body_analysis(), param_env: of_values(tcx) }
}

/// What holds in `env`, and that a value of Blood has the traits that Blood implements.
fn with_values<'tcx>(tcx: TyCtxt<'tcx>, env: TypingEnv<'tcx>) -> TypingEnv<'tcx> {
    let (own, values) = (env.param_env.caller_bounds(), of_values(tcx));
    if values.caller_bounds().is_empty() {
        return env;
    }
    if own.is_empty() {
        return TypingEnv { param_env: values, ..env };
    }
    TypingEnv { param_env: ParamEnv::new(tcx.mk_clauses_from_iter(own.iter().chain(values.caller_bounds()))), ..env }
}

/// That a value of Blood has the traits that Blood implements. These can be hundreds of bounds and nearly every question needs them,
/// so they are what rustc finds as the bounds of the module with the values: it keeps them for the run. See [`provide`].
fn of_values(tcx: TyCtxt<'_>) -> ParamEnv<'_> {
    if own_trait::take::all(tcx).is_empty() { ParamEnv::empty() } else { tcx.param_env(erased::module(tcx)) }
}

/// Where the size of a type is asked that has values of `size` words each, which have a trait that Blood implements.
pub fn for_layout(tcx: TyCtxt<'_>, size: impl Fn(usize) -> usize + Copy) -> TypingEnv<'_> {
    TypingEnv { param_env: assumed(tcx, size), ..TypingEnv::fully_monomorphized() }
}

fn assumed(tcx: TyCtxt<'_>, size: impl Fn(usize) -> usize + Copy) -> ParamEnv<'_> {
    let bounds = own_trait::take::assumed(tcx, size).map(|of| UpcastFrom::upcast_from(of, tcx));
    ParamEnv::new(tcx.mk_clauses_from_iter::<_, ty::Clause<'_>>(bounds))
}

/// Answers for the module in place of rustc, in the runs that describe the crate: they have no incremental cache.
pub fn provide(providers: &mut Providers) {
    providers.queries.param_env = |tcx, item| {
        if !erased::is_module(tcx, item) {
            return (rustc_interface::DEFAULT_QUERY_PROVIDERS.queries.param_env)(tcx, item);
        }
        assumed(tcx, |_| erased::WORDS)
    };
}

/// Where the parameters of the type `t` are used: only the bounds that hold for every value of it do.
pub fn env_of<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType) -> TypingEnv<'tcx> {
    match t.alias {
        Some(_) => without_bounds(tcx),
        None => TypingEnv::non_body_analysis(tcx, t.item),
    }
}

/// What stands in `item`, with every `Self::Item` replaced by the type it stands for, lifetimes included.
pub fn normalized<'tcx, T>(tcx: TyCtxt<'tcx>, item: DefId, value: T) -> T
where
    T: Copy + TypeFoldable<TyCtxt<'tcx>> + TypeVisitableExt<TyCtxt<'tcx>>,
{
    if !value.has_aliases() {
        return value;
    }
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(with_values(tcx, TypingEnv::non_body_analysis(tcx, item)));
    let ocx = ObligationCtxt::new(&infcx);
    let found = ocx.normalize(&ObligationCause::dummy(), env, value);
    let holds = ocx.evaluate_obligations_error_on_ambiguity().is_empty()
        && infcx.resolve_regions(CRATE_DEF_ID, env, []).is_empty();
    // What stays an alias is refused where the types are looked at.
    if holds { infcx.fully_resolve(found).unwrap_or(value) } else { value }
}
