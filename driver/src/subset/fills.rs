//! Type parameters of a function that nobody has to choose: for `impl Into<String>` it is a `String`, and for the key
//! that the `get` of a map looks for it is what the keys are.
//!
//! Each parameter has some candidates, and the first ones with which all bounds hold are taken. What the bounds say
//! about lifetimes is not looked at there. So a candidate has none in it, except where none could matter.

use super::Collector;
use super::chosen::Choice;
use crate::kinds::closure::bounds::{call_kind, is_one};
use crate::kinds::closure::waits;
use crate::erased;
use crate::generic;
use crate::kinds::own_trait;
use crate::kinds::plain::take::bound_type;
use crate::marks::ExposedType;
use crate::reader::is_of_std;
use crate::reasons;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{
    self, ClauseKind, GenericArg, GenericArgs, GenericArgsRef, GenericParamDefKind, Ty, TyCtxt,
    TypeVisitableExt,
};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_span::{DUMMY_SP, sym};
use rustc_trait_selection::traits::{Obligation, ObligationCause, ObligationCtxt};
use std::collections::BTreeSet;

/// No function has bounds for which it takes more than some tries.
const TRIES: usize = 64;

/// The compiler numbers the lifetimes without a name in a signature from 0.
pub(super) const NEW: u32 = 1 << 16;

/// Whether the lifetime is the one of a borrow that the driver has picked, and not one of the function.
fn is_for_call(lifetime: ty::Region<'_>) -> bool {
    matches!(lifetime.kind(), ty::ReLateParam(ty::LateParamRegion { kind: ty::LateParamRegionKind::Anon(n), .. }) if n >= NEW)
}

impl<'tcx> Collector<'_, 'tcx> {
    /// What `method` calls its parameters and those of its `impl`: see [`generic::arguments`].
    pub(super) fn arguments(
        &self,
        t: &ExposedType,
        method: DefId,
        choice: &Choice<'tcx>,
    ) -> Option<Result<GenericArgsRef<'tcx>, String>> {
        if choice.is_empty() && self.asks_serde(method) {
            // Its own parameters stand for themselves: see [`crate::kinds::serde`].
            return generic::arguments(self.tcx, t, method);
        }
        let args = match generic::arguments(self.tcx, t, method)? {
            Ok(args) => args,
            Err(why) => return Some(Err(why)),
        };
        let of_type: Vec<_> = match self.tcx.erase_and_anonymize_regions(t.ty(self.tcx)).kind() {
            ty::Adt(_, args) if t.alias.is_some() => args.types().collect(),
            _ => Vec::new(),
        };
        let filled = self.filled(method, args, t.elements.len(), &of_type, choice);
        Some(filled.ok_or_else(|| reasons::method_not_filled(self.unknown_bound(method).map(|(_, bound)| bound))))
    }

    /// The same for a free function, which has no type.
    pub(super) fn function_arguments(
        &self,
        item: DefId,
        choice: &Choice<'tcx>,
    ) -> Result<GenericArgsRef<'tcx>, String> {
        let args = GenericArgs::identity_for_item(self.tcx, item);
        self.filled(item, args, 0, &[], choice).ok_or_else(|| match self.unknown_bound(item) {
            Some((of, bound)) if !reasons::is_import() && own_trait::take::name(self.tcx, of).is_some() => {
                format!("it needs `{}: {}`, and {}", bound.parameter, bound.of, own_trait::take::FIXED)
            }
            Some((of, bound)) => {
                let could = of.is_local() && own_trait::take::can_have_arguments(self.tcx, of);
                reasons::function_not_filled(Some(bound), could)
            }
            None => reasons::function_not_filled(None, false),
        })
    }

    /// A bound on a parameter of `item` alone that no value of Blood can meet, and its trait.
    pub(super) fn unknown_bound(&self, item: DefId) -> Option<(DefId, reasons::Unknown)> {
        let tcx = self.tcx;
        let with = erased::arguments(tcx, item, |_| erased::WORDS, |p| tcx.mk_param_from_def(p));
        let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
        bounds.iter().find_map(|bound| match bound.kind().skip_binder() {
            // What a closure needs is for [`Self::closure_bounds`] to say.
            ClauseKind::Trait(of) if call_kind(tcx, of.def_id()).is_none() => {
                let ty::Param(p) = *of.self_ty().kind() else { return None };
                // Of a trait's method, `Self` is the type that has it.
                if (p.index as usize) < tcx.generics_of(item).parent_count {
                    return None;
                }
                let any = ty::EarlyBinder::bind(of.trait_ref).instantiate(tcx, with);
                if any.has_escaping_bound_vars()
                    || generic::holds(tcx, generic::without_bounds(tcx), tcx.erase_and_anonymize_regions(any))
                {
                    return None;
                }
                // As everybody writes it: `Self::Item`.
                let spelled = |arg: ty::GenericArg<'tcx>| match arg.as_type().map(Ty::kind) {
                    Some(ty::Alias(ty::Projection, of)) if of.self_ty().is_param(0) && tcx.trait_of_assoc(item).is_some() => {
                        format!("Self::{}", tcx.item_name(of.def_id))
                    }
                    _ => arg.to_string(),
                };
                let more: Vec<_> = of.trait_ref.args[1..].iter().map(|arg| spelled(*arg)).collect();
                let more = if more.is_empty() { String::new() } else { format!("<{}>", more.join(", ")) };
                let unknown = reasons::Unknown {
                    parameter: p.name.to_string(),
                    of: format!("{}{more}", tcx.item_name(of.def_id())),
                    is_bare_serde: erased::is_of_bare_serde(tcx, of.def_id()),
                };
                Some((of.def_id(), unknown))
            }
            _ => None,
        })
    }

    /// `args` with a type for each parameter that `item` has itself. One is a new parameter for Blood if it can be:
    /// they have the numbers from `count` on.
    pub(super) fn filled(
        &self,
        item: DefId,
        args: GenericArgsRef<'tcx>,
        count: usize,
        of_type: &[Ty<'tcx>],
        choice: &Choice<'tcx>,
    ) -> Option<GenericArgsRef<'tcx>> {
        let tcx = self.tcx;
        let in_type = self.closures_in_type(item, args);
        let choice = &[&choice[..], &in_type].concat();
        let chosen = |index: u32| choice.iter().find(|(of, _)| *of == index).map(|(_, is)| *is);
        let args = GenericArgs::for_item(tcx, item, |p, _| chosen(p.index).unwrap_or(args[p.index as usize]));
        let own = &tcx.generics_of(item).own_params;
        // One that stands for a closure stays what it is.
        let is_type = |p: &&ty::GenericParamDef| {
            matches!(p.kind, GenericParamDefKind::Type { .. })
                && !is_one(tcx, item, p.index)
                && chosen(p.index).is_none()
        };
        if own.iter().any(|p| matches!(p.kind, GenericParamDefKind::Const { .. }) && chosen(p.index).is_none()) {
            return None;
        }
        let mut found: Vec<Vec<Ty<'tcx>>> = vec![Vec::new()];
        let mut open: Vec<_> = own.iter().filter(is_type).collect();
        // What a future gives has to be known before the future is.
        open.sort_by_key(|p| waits::is_future(tcx, item, p.index));
        let with = |types: &[Ty<'tcx>]| {
            GenericArgs::for_item(tcx, item, |p, _| {
                let at = open.iter().position(|own| own.index == p.index);
                at.and_then(|at| types.get(at)).map_or(args[p.index as usize], |ty| (*ty).into())
            })
        };
        let picked: BTreeSet<usize> = choice.iter().filter_map(|(_, is)| is.as_type()).flat_map(|ty| erased::new_in(tcx, ty, count)).collect();
        let first = count + picked.len();
        for p in &open {
            found = (found.iter())
                .flat_map(|some| {
                    // What one can be may depend on those in front of it, as in `range<T, R: RangeBounds<T>>`.
                    let mut known = self.candidates(item, with(some), p, of_type);
                    // The key that a free function looks for is what its keys are, too.
                    let is_value = |ty: &&Ty<'tcx>| erased::parameter(tcx, **ty).is_some();
                    known.extend(some.iter().filter(is_value).filter(|ty| is_connected(tcx, item, with(some), p, **ty)));
                    if !choice.is_empty() {
                        known.extend(self.follows(item, with(some), p));
                    }
                    // A text that only has to be written somewhere is lent, and not moved.
                    let text_first = known.first().is_some_and(|ty| *ty == tcx.types.str_)
                        && self.is_written(item, p);
                    // Numbers without gaps: a parameter that Rust fills has none.
                    let numbers: BTreeSet<usize> = some.iter().flat_map(|ty| erased::new_in(tcx, *ty, first)).collect();
                    let number = first + numbers.len();
                    let is_copy = erased::is_copy(tcx, item, p.index);
                    let new = erased::stand_in(tcx, erased::WORDS, number, is_copy);
                    let new = if waits::is_open(tcx, item, p.index) { self.ready_with(new).unwrap_or(new) } else { new };
                    let all: Vec<_> = if text_first {
                        known.into_iter().chain([new]).collect()
                    } else {
                        std::iter::once(new).chain(known).collect()
                    };
                    all.into_iter().map(|ty| [&some[..], &[ty]].concat())
                })
                .take(TRIES)
                .collect();
        }
        let fitting: Vec<_> =
            found.iter().map(|types| with(types)).filter(|args| erased::holds(tcx, item, args)).collect();
        let found = fitting.iter().find(|args| self.has_known_types(item, args)).or(fitting.first());
        found.map(|args| self.tied(item, args)).or_else(|| {
            let closures = self.closures_by_trait(item, choice);
            let with_closures = [&choice[..], &closures].concat();
            if closures.is_empty() { None } else { self.filled(item, args, count, of_type, &with_closures) }
        })
    }

    /// `args` with a lifetime of the function for each borrow that a mark picks, where a bound needs the two to be the same:
    /// `&Store: Into<Context<'a>>` holds for `&'a Store` alone. That is one way to call the function, like any other. So the
    /// borrow is one for `'a` from there on, and everything that is asked of a signature is asked of this one, as if the crate
    /// had written it so.
    fn tied(&self, item: DefId, args: GenericArgsRef<'tcx>) -> GenericArgsRef<'tcx> {
        let tcx = self.tcx;
        let all = |args| tcx.predicates_of(item).instantiate(tcx, args).predicates;
        let names = |bound: &ty::Clause<'tcx>, lifetime| {
            let mut found = false;
            tcx.for_each_free_region(bound, |r| found |= r == lifetime);
            found
        };
        let is_trait = |bound: &ty::Clause<'tcx>| {
            matches!(bound.kind().skip_binder(), ClauseKind::Trait(_) | ClauseKind::Projection(_))
        };
        let holds = |args, lifetime| {
            let bounds = all(args).into_iter().filter(|bound| is_trait(bound) && names(bound, lifetime));
            bounds.into_iter().all(|bound| generic::holds(tcx, generic::without_bounds(tcx), bound))
        };
        let mut picked = Vec::new();
        tcx.for_each_free_region(&args, |r| picked.extend(is_for_call(r).then_some(r)));
        picked.into_iter().fold(args, |args, lifetime| {
            if holds(args, lifetime) {
                return args;
            }
            let to = |own: ty::Region<'tcx>| ty::fold_regions(tcx, args, |r, _| if r == lifetime { own } else { r });
            let own = args.regions().filter(|own| !is_for_call(*own));
            own.map(|own| (own, to(own))).find(|(own, args)| holds(args, *own)).map_or(args, |(_, args)| args)
        })
    }

    /// Whether the arguments have no instance of an exposed type that Blood has no name for: for `&mut IndexMap<K, V, S2>`
    /// it is better to find an `S2` that gives one than to take any.
    fn has_known_types(&self, item: DefId, args: GenericArgsRef<'tcx>) -> bool {
        let inputs = self.tcx.fn_sig(item).instantiate(self.tcx, args).skip_binder().inputs();
        let mut parts = inputs.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
        parts.all(|ty| match ty.ty_adt_def() {
            Some(adt) => self.types.iter().all(|t| t.item != adt.did()) || self.exposed_with(ty).is_some(),
            None => true,
        })
    }

    /// Whether an argument is a `p` itself or an `Option` of one, of which `item` wants nothing but the text.
    fn is_written(&self, item: DefId, p: &ty::GenericParamDef) -> bool {
        let tcx = self.tcx;
        let is_it = |ty: Ty<'tcx>| ty.is_param(p.index);
        let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
        let asks = |name| {
            bounds.iter().any(|bound| match bound.kind().skip_binder() {
                ClauseKind::Trait(of) => is_it(of.self_ty()) && tcx.is_diagnostic_item(name, of.def_id()),
                _ => false,
            })
        };
        let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
        let value = |ty: Ty<'tcx>| match *ty.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => args.type_at(0),
            _ => ty,
        };
        (asks(sym::Display) || asks(sym::ToString)) && inputs.iter().any(|ty| is_it(value(*ty)))
    }

    /// What the parameter `p` of `item` could be, next to a new one of Blood.
    fn candidates(
        &self,
        item: DefId,
        args: GenericArgsRef<'tcx>,
        p: &ty::GenericParamDef,
        of_type: &[Ty<'tcx>],
    ) -> Vec<Ty<'tcx>> {
        let tcx = self.tcx;
        let is_it = |ty: Ty<'tcx>| ty.is_param(p.index);
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate_identity());
        let uses = |ty: Ty<'tcx>| ty.walk().filter_map(|part| part.as_type()).filter(|ty| is_it(*ty)).count();
        let bounds = tcx.predicates_of(item).instantiate(tcx, args).predicates;
        // The one type of which a range is.
        let is_of_range = bounds.iter().any(|bound| match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => {
                tcx.is_diagnostic_item(sym::RangeBounds, of.def_id())
                    && signature.inputs().contains(&of.self_ty())
                    && of.trait_ref.args.types().nth(1).is_some_and(is_it)
            }
            _ => false,
        });
        // The wrapper names no parameter: the compiler has to see from the arguments what it is.
        // A result that can be any collection of the items, as that of `collect`, is a list of them.
        if signature.inputs().iter().all(|ty| uses(*ty) == 0) && is_it(signature.output()) {
            let of = bounds.iter().filter_map(|bound| match bound.kind().skip_binder() {
                ClauseKind::Trait(of) if is_it(of.self_ty()) => of.trait_ref.args.types().nth(1),
                _ => None,
            });
            let of = of.map(|of| generic::normalized(tcx, item, of)).filter(|of| is_owned(*of) || self.copied(*of, "").is_some());
            return of.filter_map(|of| self.list_of(of)).collect();
        }
        let is_given = waits::is_given(tcx, item, p.index);
        if is_given && let Some(future) = bounds.iter().find_map(|bound| {
            let of = bound.as_projection_clause()?.skip_binder();
            if is_it(of.self_ty()) { self.ready_future(ClauseKind::Projection(of)) } else { None }
        }) {
            return vec![future];
        }
        if signature.inputs().iter().all(|ty| uses(*ty) == 0) && !is_of_range && !is_given {
            return Vec::new();
        }
        let string = tcx.type_of(tcx.lang_items().string().expect("there is one")).instantiate_identity();
        let mut found: Vec<Ty<'tcx>> = Vec::new();
        for (at, ty) in of_type.iter().enumerate() {
            if is_in_place_of(tcx, item, p, at) || is_connected(tcx, item, args, p, *ty) {
                found.extend(borrowed(tcx, *ty));
                found.push(*ty);
            }
        }
        let is_bound = bounds.iter().any(|bound| match bound.kind().skip_binder() {
            ClauseKind::TypeOutlives(of) => is_it(of.0),
            _ => false,
        });
        // An `async` function has all its parameters in its result, whatever the future gives in the end.
        let output = self.future_output(item, signature.output()).unwrap_or(signature.output());
        // See `is_for_call`.
        let is_alone = !is_bound
            && uses(output) == 0
            && signature.inputs().iter().map(|ty| uses(*ty)).sum::<usize>() == 1
            && signature.inputs().iter().any(|ty| is_it(*ty));
        let for_call = ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(NEW + p.index));
        let text = |found: &mut Vec<Ty<'tcx>>| {
            found.push(tcx.types.str_);
            found.extend(is_alone.then(|| Ty::new_imm_ref(tcx, for_call, tcx.types.str_)));
            found.push(string);
        };
        for bound in &bounds {
            match bound.kind().skip_binder() {
                ClauseKind::Trait(of) if is_it(of.self_ty()) => {
                    let named = |name| tcx.is_diagnostic_item(name, of.def_id());
                    let target = of.trait_ref.args.types().nth(1);
                    match target {
                        Some(target) if named(sym::Into) => found.push(target),
                        Some(target) if named(sym::AsRef) || named(sym::Borrow) => match *target.kind() {
                            // Bytes need not be a text, and Blood passes a text for them as well.
                            ty::Slice(of) => {
                                found.push(target);
                                found.extend(is_alone.then(|| Ty::new_imm_ref(tcx, for_call, target)));
                                found.extend(self.list_of(of));
                            }
                            _ => text(&mut found),
                        },
                        // Where it starts and where it ends.
                        Some(of) if named(sym::RangeBounds) => {
                            let end = bound_type(tcx).map(|bound| {
                                Ty::new_adt(tcx, tcx.adt_def(bound), tcx.mk_args(&[of.into()]))
                            });
                            found.extend(end.map(|end| Ty::new_tup(tcx, &[end, end])));
                        }
                        None if named(sym::ToString) || named(sym::Display) => text(&mut found),
                        // An address, a name or a URL of some library: a text, if that is one.
                        None if !is_general(tcx, of.def_id()) && !(reasons::is_import() && changes(tcx, of.def_id())) => {
                            text(&mut found)
                        }
                        _ => {}
                    }
                }
                ClauseKind::Projection(of)
                    // Anything with these items: a list, if that is one.
                    if is_it(of.self_ty()) =>
                {
                    found.extend(of.term.as_type().and_then(|of| self.list_of(of)));
                }
                _ => {}
            }
        }
        let is_short = |ty: &Ty<'tcx>| matches!(ty.kind(), ty::Ref(lifetime, ..) if is_for_call(*lifetime));
        found.retain(|ty| is_owned(*ty) || is_short(ty) && !ty.has_param() && !ty.has_aliases());
        // The last way: whatever has the trait, in a box.
        found.extend(self.box_for(&bounds, |ty| is_it(ty)));
        found
    }

    /// The one type that the parameter `p` can be, if the bounds say so: of `impl Into<Context<'a, T>>` that is `&Context<u8>`,
    /// `T` is `u8`.
    fn follows(&self, item: DefId, args: GenericArgsRef<'tcx>, p: &ty::GenericParamDef) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(generic::without_bounds(tcx));
        let ocx = ObligationCtxt::new(&infcx);
        let (cause, open) = (ObligationCause::dummy(), infcx.next_ty_var(DUMMY_SP));
        let args = GenericArgs::for_item(tcx, item, |of, _| {
            if of.index == p.index { open.into() } else { args[of.index as usize] }
        });
        for bound in tcx.predicates_of(item).instantiate(tcx, args).predicates {
            // Only what has all its other types says something.
            if bound.has_infer() && !bound.has_non_region_param() {
                ocx.register_obligation(Obligation::new(tcx, cause.clone(), env, bound));
            }
        }
        if !ocx.try_evaluate_obligations().is_empty() {
            return None;
        }
        let found = infcx.resolve_vars_if_possible(open);
        (!found.has_infer() && !found.has_aliases()).then_some(found)
    }

    /// `Vec<of>`
    pub fn list_of(&self, of: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        let vec = tcx.get_diagnostic_item(sym::Vec)?;
        let global = tcx.lang_items().global_alloc_ty()?;
        let args = [GenericArg::from(of), tcx.type_of(global).instantiate_identity().into()];
        Some(Ty::new_adt(tcx, tcx.adt_def(vec), tcx.mk_args(&args)))
    }
}

/// Whether nothing of the type is open, and it has no lifetime.
fn is_owned(ty: Ty<'_>) -> bool {
    !ty.has_param() && !ty.has_aliases() && !ty.walk().any(|part| part.as_region().is_some())
}

/// Whether the trait says what a value can do, and nothing about what it means. Of the traits of `std`, only the one for
/// addresses is another.
fn is_general(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    is_of_std(tcx, trait_) && tcx.item_name(trait_).as_str() != "ToSocketAddrs"
}

/// Whether the trait has a method that changes the value, as `write_str` does. What a function writes into a text that it was
/// given by value is lost.
fn changes(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    let mut all = ty::elaborate::supertrait_def_ids(tcx, trait_);
    all.any(|of| {
        tcx.associated_items(of).in_definition_order().filter(|item| item.is_method()).any(|item| {
            let signature = tcx.fn_sig(item.def_id).instantiate_identity().skip_binder();
            matches!(signature.inputs()[0].kind(), ty::Ref(_, _, ty::Mutability::Mut))
        })
    })
}

/// Whether the method takes another value of its type, with `p` as the type argument number `at`: the `S2` of
/// `union(&self, other: &IndexSet<T, S2>)` can be what this set has there.
fn is_in_place_of(tcx: TyCtxt<'_>, item: DefId, p: &ty::GenericParamDef, at: usize) -> bool {
    let Some(of) = tcx.impl_of_assoc(item) else { return false };
    let Some(own) = tcx.type_of(of).instantiate_identity().ty_adt_def() else { return false };
    let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
    inputs.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type()).any(|ty| match ty.kind() {
        ty::Adt(adt, args) => *adt == own && args.types().nth(at).is_some_and(|ty| ty.is_param(p.index)),
        _ => false,
    })
}

/// Whether a bound of `item` says something about `p` and `of_type` together, as `K: Borrow<Q>` does. Without one,
/// that `of_type` meets the bounds of `p` is chance: `()` is a layer of `tower` that does nothing.
fn is_connected<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    args: GenericArgsRef<'tcx>,
    p: &ty::GenericParamDef,
    of_type: Ty<'tcx>,
) -> bool {
    let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
    bounds.iter().any(|bound| {
        let (args_of, is) = match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => (of.trait_ref.args, None),
            ClauseKind::Projection(of) => (of.projection_term.args, of.term.as_type()),
            _ => return false,
        };
        let parts = args_of.types().chain(is).flat_map(|ty| ty.walk());
        let named: Vec<u32> = parts
            .filter_map(|part| match part.as_type()?.kind() {
                ty::Param(of) => Some(of.index),
                _ => None,
            })
            .collect();
        let is_it = |index: &u32| {
            *index != p.index
                && args[*index as usize].as_type().is_some_and(|ty| {
                    let ty = tcx.erase_and_anonymize_regions(ty);
                    ty.walk().any(|part| part.as_type() == Some(of_type))
                })
        };
        named.contains(&p.index) && named.iter().any(is_it)
    })
}

/// What a value of the type can be looked for by: a `String` by a `str`.
fn borrowed<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
    match *ty.kind() {
        ty::Ref(_, to, _) => Some(to),
        ty::Adt(adt, _) if tcx.is_lang_item(adt.did(), rustc_hir::LangItem::String) => Some(tcx.types.str_),
        ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Vec, adt.did()) => {
            Some(Ty::new_slice(tcx, args.type_at(0)))
        }
        _ => None,
    }
}
