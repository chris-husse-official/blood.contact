//! What the bounds of a function or a container come down to for the values of Blood in it: asks rustc's trait solver.

use super::WORDS;
use super::bounds::{GIVEN, OWN_IMPL, implied, is_of_bare_serde, known};
use super::stand::{arguments, is_added, is_value, parameter};
use crate::generic;
use crate::kinds::{apart, own_trait};
use crate::marks::ExposedType;
use crate::reasons;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::traits::BuiltinImplSource;
use rustc_middle::ty::elaborate::elaborate;
use rustc_middle::ty::{self, Clause, ClauseKind, GenericArgsRef, Ty, TyCtxt, Upcast};
use rustc_span::sym;
use rustc_trait_selection::traits::{Obligation, ObligationCause, ObligationCtxt};
use std::collections::BTreeSet;

/// The parameters in the type, in the order of their numbers.
fn parameters<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> BTreeSet<usize> {
    ty.walk().filter_map(|part| parameter(tcx, part.as_type()?)).collect()
}

/// What each parameter needs, by its number.
pub type Needs = BTreeSet<(usize, &'static str)>;

/// What `bounds` ask of the parameters, or why no type of Blood can have it.
pub fn needs<'tcx>(tcx: TyCtxt<'tcx>, bounds: &[Clause<'tcx>]) -> Result<Needs, String> {
    let mut found = told_apart(tcx, bounds);
    let mut left: Vec<(Clause<'tcx>, usize)> = bounds.iter().map(|b| (*b, 0)).collect();
    while let Some((bound, depth)) = left.pop() {
        // Each lifetime of a `for<'a>` is as good as any other here.
        match tcx.instantiate_bound_regions_with_erased(bound.kind()) {
            ClauseKind::Trait(of) => {
                let ty = of.self_ty();
                let all: BTreeSet<_> = of.trait_ref.args.types().flat_map(|ty| parameters(tcx, ty)).collect();
                if all.is_empty() || is_for_all(tcx, of.def_id()) {
                    continue;
                }
                // A trait of the crate's own, which can have parameters of the same function.
                if let (Some(p), Some(own)) = (parameter(tcx, ty), own_trait::take::need(tcx, of.trait_ref)) {
                    let (need, others) = own?;
                    found.insert((p, need));
                    found.extend(own_trait::take::given(tcx, of.def_id(), &others).map(|p| (p, GIVEN)));
                    found.extend(others.into_iter().chain([p]).map(|p| (p, OWN_IMPL)));
                    let above = tcx.explicit_super_predicates_of(of.def_id()).iter_instantiated_copied(tcx, of.trait_ref.args);
                    left.extend(above.map(|(bound, _)| (bound, depth + 1)));
                    continue;
                }
                // `PartialOrd<u8>` is not what a value of Blood has by itself.
                let of_itself = of.trait_ref.args.types().all(|other| other == ty);
                let known = known(tcx, of.def_id()).filter(|_| of_itself && own_trait::take::name(tcx, of.def_id()).is_none());
                if let (Some(name), Some(p)) = (known, parameter(tcx, ty)) {
                    found.insert((p, name));
                    found.extend(implied(name).iter().map(|name| (p, *name)));
                } else if tcx.is_diagnostic_item(sym::Any, of.def_id()) {
                    if apart::count(tcx).is_some() {
                        continue;
                    }
                    return Err(reasons::needs_any());
                } else if depth > 8 {
                    return Err(format!("it needs `{}`, which is too deep to follow", of.trait_ref));
                } else {
                    // An `impl` for other types that says more about these.
                    let env = generic::without_bounds(tcx);
                    // `Self::Item` in the bound of a trait's method, say.
                    let of_trait = tcx.erase_and_anonymize_regions(of.trait_ref);
                    let of_trait = tcx.try_normalize_erasing_regions(env, of_trait).unwrap_or(of_trait);
                    match tcx.codegen_select_candidate(env.as_query_input(of_trait)) {
                        Ok(rustc_middle::traits::ImplSource::UserDefined(by)) => {
                            let of_value = tcx.type_of(by.impl_def_id).instantiate_identity();
                            if let (true, Some(p)) = (is_value(tcx, of_value), parameter(tcx, ty))
                                && !is_added(tcx, by.impl_def_id)
                            {
                                found.insert((p, OWN_IMPL));
                            }
                            let more = tcx.predicates_of(by.impl_def_id).instantiate(tcx, by.args);
                            left.extend(more.predicates.into_iter().map(|bound| (bound, depth + 1)));
                        }
                        // A `dyn Trait` has its functions with it, whatever they ask of the values.
                        Ok(rustc_middle::traits::ImplSource::Builtin(BuiltinImplSource::Object(_), _)) => {}
                        // What the compiler itself gives to a tuple, say, needs the same of its parts.
                        _ => match known {
                            Some(name) => found.extend(all.into_iter().map(|p| (p, name))),
                            None if is_of_bare_serde(tcx, of.def_id()) => {
                                return Err(reasons::serde_without_texts(tcx.item_name(of.def_id())));
                            }
                            None => return Err(reasons::no_such_value(of.trait_ref, tcx.item_name(of.def_id()))),
                        },
                    }
                }
            }
            _ => {}
        }
    }
    Ok(found)
}

/// The parameters that Rust may ask for their type, in a crate that tells types apart: those that live for ever.
fn told_apart<'tcx>(tcx: TyCtxt<'tcx>, bounds: &[Clause<'tcx>]) -> Needs {
    if apart::count(tcx).is_none() {
        return Needs::new();
    }
    let for_ever = elaborate(tcx, bounds.iter().copied()).filter_map(|bound| match bound.kind().skip_binder() {
        ClauseKind::TypeOutlives(ty::OutlivesPredicate(ty, lifetime)) if lifetime.is_static() => Some(ty),
        _ => None,
    });
    for_ever.flat_map(|ty| parameters(tcx, ty)).map(|p| (p, apart::NEED)).collect()
}

/// Whether the text that the trait `of` gives for `ty` has the text of a value of Blood in it.
pub fn shows_values<'tcx>(tcx: TyCtxt<'tcx>, of: DefId, ty: Ty<'tcx>) -> bool {
    let bound = ty::TraitRef::new(tcx, of, [ty]).upcast(tcx);
    needs(tcx, &[bound]).map_or(true, |needs| needs.iter().any(|(_, need)| *need == "show"))
}

/// Whether all types of Blood that a container may hold have the trait in Rust.
fn is_for_all(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    let lang = [
        LangItem::Sized,
        LangItem::Sync,
        LangItem::Unpin,
        LangItem::MetaSized,
        LangItem::PointeeSized,
        // Of the arguments of a closure, which are always one.
        LangItem::Tuple,
    ];
    lang.iter().any(|item| tcx.is_lang_item(trait_, *item)) || tcx.is_diagnostic_item(sym::Send, trait_)
}

/// The bounds that hold where `item` is called with `args`. Those on closures are for [`crate::kinds::closure`].
fn bounds<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> Vec<Clause<'tcx>> {
    let mut bounds = tcx.predicates_of(item).instantiate(tcx, args).predicates;
    bounds.retain(|bound| {
        let of = match bound.kind().skip_binder() {
            // `&mut F: FnMut()` is one on the closure, too.
            ClauseKind::Trait(of) if tcx.fn_trait_kind_from_def_id(of.def_id()).is_some() => of.self_ty().peel_refs(),
            ClauseKind::Projection(of) if tcx.is_lang_item(of.projection_term.def_id, LangItem::FnOnceOutput) => of.projection_term.self_ty().peel_refs(),
            ClauseKind::Trait(of) => of.self_ty(),
            ClauseKind::Projection(of) => of.projection_term.self_ty(),
            ClauseKind::TypeOutlives(of) => of.0,
            _ => return true,
        };
        !matches!(of.kind(), ty::Param(_))
    });
    bounds
}

/// What the method or function `item` needs.
pub fn needs_of<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> Result<Needs, String> {
    needs(tcx, &bounds(tcx, item, args))
}

/// What the `pub type` itself asks for, as in `pub type Queue<T: PartialEq> = ..`, and the type that it is for. Rust
/// ignores the first, and Blood does not.
pub fn written<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType) -> Result<Needs, String> {
    let alias = t.alias.expect("only a `pub type` has parameters for Blood");
    let args = arguments(tcx, alias, |_| WORDS, |_| tcx.lifetimes.re_erased.into());
    let mut all = needs(tcx, &bounds(tcx, alias, args))?;
    if let ty::Adt(adt, of_type) = tcx.type_of(alias).instantiate(tcx, args).kind() {
        // Its `Drop` has the same.
        all.extend(needs(tcx, &bounds(tcx, adt.did(), of_type))?);
    }
    Ok(all)
}

/// Whether all bounds of `item` hold for `args`.
pub fn holds<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> bool {
    hold(tcx, item, args, |_| true)
}

/// The same for an `impl` by which closures have a trait, with the closure `of`. What that asks of a type that it has from another
/// trait of the closure's, `<F as Run<M>>::Out: Into<u64>`, only the compiler can say, of the closure in the wrapper.
pub fn holds_for_closure<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>) -> bool {
    hold(tcx, item, args, |bound| match bound.kind().skip_binder() {
        ClauseKind::Trait(of) => !matches!(of.self_ty().kind(), ty::Alias(_, of) if matches!(of.args.types().next().map(Ty::kind), Some(ty::Param(_)))),
        _ => true,
    })
}

fn hold<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>, is_known: impl Fn(&Clause<'tcx>) -> bool) -> bool {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(generic::without_bounds(tcx));
    let ocx = ObligationCtxt::new(&infcx);
    let cause = ObligationCause::dummy();
    let bounds: Vec<_> = bounds(tcx, item, args).into_iter().filter(is_known).collect();
    let bounds = ocx.normalize(&cause, env, bounds);
    ocx.register_obligations(bounds.into_iter().map(|bound| Obligation::new(tcx, cause.clone(), env, bound)));
    ocx.evaluate_obligations_error_on_ambiguity().is_empty()
}
