//! The type parameters of a function that stand for closures, and what their bounds say.

use super::waits::{self, Waits};
use crate::generic;
use crate::kinds::closure_kept::{Copies, Kept};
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
    pub copies: Copies,
    /// Whether what it gives has a lifetime with a name, which isn't one of each call.
    pub is_named: bool,
    /// Whether it is a closure by another trait only: see [`super::by_trait`].
    pub is_by_trait: bool,
    /// The number of the first parameter of this type, if there are several.
    pub same: Option<usize>,
    /// Whether the answer is a future, of which `result` is what it gives.
    pub waits: Option<Waits>,
    /// A tuple.
    pub parameters: Ty<'tcx>,
    pub result: Ty<'tcx>,
}

impl<'tcx> Bounds<'tcx> {
    /// Every type that crosses when one of the closures is called.
    pub fn types(&self) -> impl Iterator<Item = Ty<'tcx>> {
        self.known.iter().flat_map(|(_, bound)| [bound.parameters, bound.result])
    }

    /// What each of them gets, as a tuple.
    pub fn parameters(&self) -> impl Iterator<Item = Ty<'tcx>> {
        self.known.iter().map(|(_, bound)| bound.parameters)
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

    /// `signature` with the parameter for each future that is a `Ready` in `args`: see [`waits::is_open`].
    pub fn in_signature(&self, tcx: TyCtxt<'tcx>, item: DefId, args: GenericArgsRef<'tcx>, signature: ty::FnSig<'tcx>) -> ty::FnSig<'tcx> {
        let own = &tcx.generics_of(item).own_params;
        let open: Vec<_> = own.iter().filter(|p| self.has(p.index) && waits::is_open(tcx, item, p.index)).collect();
        if open.is_empty() {
            return signature;
        }
        let itself = |ty: &Ty<'tcx>| {
            let found = open.iter().find(|p| args[p.index as usize] == (*ty).into());
            found.map_or(*ty, |p| tcx.mk_param_from_def(p).expect_ty())
        };
        let types: Vec<_> = signature.inputs().iter().map(itself).chain([signature.output()]).collect();
        ty::FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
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

/// How often one may call what has the trait, if it is one for closures.
pub fn call_kind(tcx: TyCtxt<'_>, trait_: DefId) -> Option<ClosureKind> {
    tcx.fn_trait_kind_from_def_id(trait_).or_else(|| tcx.async_fn_trait_kind_from_def_id(trait_))
}

/// Whether the type parameter number `index` of `item` stands for a closure: a bound says how to call it.
pub fn is_one(tcx: TyCtxt<'_>, item: DefId, index: u32) -> bool {
    let is_call = tcx.predicates_of(item).predicates.iter().any(|(bound, _)| {
        let Some(bound) = bound.as_trait_clause() else { return false };
        call_kind(tcx, bound.def_id()).is_some()
            && bound.self_ty().skip_binder().is_param(index)
    });
    is_call || waits::is_taken(tcx, item, index)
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
        // What a future gives in the end: it has the closure for as long as somebody waits for it, and that is lent.
        // With its lifetimes: whether a type is a future can depend on them.
        let output = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args)).output();
        let has_futures = tcx.lang_items().future_trait().is_some();
        let output = has_futures.then(|| self.future_output(item, output)).flatten().unwrap_or(output);
        // `F::Output` is what the closure gives, and not the closure.
        let output = generic::normalized(tcx, item, output);
        let mut found = Vec::new();
        for generic in &own {
            let index = generic.index;
            let of = |ty: Ty<'tcx>| parameter(ty) == Some(index);
            let is_call = |b: &ty::Clause<'tcx>| {
                let bound = b.as_trait_clause().filter(|b| of(b.self_ty().skip_binder()));
                bound.is_some_and(|b| call_kind(tcx, b.def_id()).is_some())
            };
            let given = args[index as usize].as_type().and_then(|ty| self.in_ready(ty)).filter(|_| waits::is_open(tcx, item, index));
            let is_taken = given.is_some() || waits::is_taken(tcx, item, index);
            let is_by_trait = !bounds.iter().any(is_call) && !is_taken;
            let bounds = match args[index as usize].as_type().filter(|ty| of(*ty)) {
                Some(ty) => self.seen_through(ty, bounds.clone()),
                // What is asked of the future is asked of what the closure makes.
                None if given.is_some() => {
                    let itself = ty::GenericArgs::for_item(tcx, item, |p, _| if p.index == index { tcx.mk_param_from_def(p) } else { args[p.index as usize] });
                    tcx.predicates_of(item).instantiate_own(tcx, itself).map(|(bound, _)| bound).collect()
                }
                None => bounds.clone(),
            };
            let traits = || {
                bounds.iter().filter_map(|b| b.as_trait_clause()).filter(|b| of(b.self_ty().skip_binder()))
            };
            let calls: Vec<_> = traits().filter_map(|b| Some((call_kind(tcx, b.def_id())?, b))).collect();
            let call = self.most_general(item, generic.name, &calls)?;
            // A future that the function takes is what a closure gives that is called once.
            let future = || traits().find(|b| tcx.is_lang_item(b.def_id(), LangItem::Future)).filter(|_| is_taken);
            let is_future = call.is_none();
            let Some((kind, call)) = call.or_else(|| Some((ClosureKind::FnOnce, future()?))) else { continue };
            let name = generic.name;
            let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
            let all: Vec<_> = (0..inputs.len()).filter(|i| of(inputs[*i].peel_refs())).collect();
            let same = all.first().copied().filter(|_| all.len() > 1);
            if !inputs.iter().flat_map(|ty| ty.walk()).any(|part| part.as_type().is_some_and(of)) {
                let why = format!("`{name}` is a closure that no parameter takes, so Blood cannot say which: leave it out");
                return Err(reasons::advised(&why).into());
            }
            let mut others = Vec::new();
            for bound in traits() {
                let is_auto = tcx.trait_is_auto(bound.def_id());
                let is_harmless = is_auto
                    || is_future && tcx.is_lang_item(bound.def_id(), LangItem::Future)
                    || call_kind(tcx, bound.def_id()).is_some()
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
                    others.push(bound);
                }
            }
            // Bounds that say so in passing, such as `Option<F>: Clone`, are refused with all others.
            let copies = self.copies_by_bounds(&traits().map(|bound| bound.def_id()).collect::<Vec<_>>());
            let traits: Vec<_> = traits().map(|bound| bound.def_id()).collect();
            let has_lifetime = bounds.iter().any(|bound| match bound.kind().skip_binder() {
                ty::ClauseKind::TypeOutlives(ty::OutlivesPredicate(ty, _)) => of(ty),
                _ => false,
            });
            // A result with the closure in it may be there for as long as that is, and the caller may have one that is there
            // for ever.
            let is_given_back = output.walk().filter_map(|part| part.as_type()).any(of);
            if given.is_some() && output.walk().any(|part| part == args[index as usize]) {
                return Err(format!("its result has the future `{name}` in its type, which has no name: box it"));
            }
            let mut kept = self.kept_by_bounds(kind, &traits, has_lifetime || is_given_back);
            let result = bounds.iter().filter_map(|b| b.as_projection_clause()).find(|b| {
                of(b.skip_binder().projection_term.self_ty())
                    && [LangItem::FnOnceOutput, LangItem::AsyncFnOnceOutput, LangItem::FutureOutput].iter().any(|of| tcx.is_lang_item(b.item_def_id(), *of))
            });
            let parameters = call.map_bound(|call| if is_future { tcx.types.unit } else { call.trait_ref.args.type_at(1) });
            let result = result.and_then(|b| b.map_bound(|b| b.term.as_type()).transpose());
            let Some(result) = result.or(given.map(ty::Binder::dummy)) else {
                let why = format!("`{name}` is a closure that may give anything: say what, as in `Fn() -> u64`");
                return Err(reasons::advised(&why).into());
            };
            if !others.is_empty() {
                let pointer = self.pointer_to(parameters, result);
                let ty = args[index as usize].expect_ty();
                if let Some(bound) = others.iter().find(|bound| !self.is_of_pointer(item, **bound, ty, pointer)) {
                    let of = tcx.def_path_str(bound.def_id());
                    return Err(format!("`{name}` is a closure that is `{of}`, too, which Blood's are not, and no function pointer is"));
                }
                kept = Some(Kept { send: true, sync: true, copies: Copies::None, pointer: true });
            }
            // Each copy of a `FnOnce` would take the state. One that can be called again is a `FnOnce`, too.
            let is_shared = kept.is_some_and(|kept| kept.copies != Copies::None || kept.pointer);
            let kind = if kind == ClosureKind::FnOnce && is_shared || kept.is_some_and(|kept| kept.pointer) { ClosureKind::Fn } else { kind };
            let is_async = waits::is_async(tcx, call.def_id());
            let mut bound = self.bound(item, (kind, kept), parameters, result, is_async);
            if is_future {
                bound.waits = Some(Waits::Itself);
            }
            found.push((index, Bound { copies, is_by_trait, same, ..bound }));
        }
        Ok(Bounds { known: found })
    }

    /// Of several ways to call one closure, the one that the others are a case of: `FnMut(A) + FnMut(A::Item<'_>)` gets an item with
    /// any lifetime, also where `A` has one that is longer.
    fn most_general(
        &self,
        item: DefId,
        name: rustc_span::Symbol,
        calls: &[(ClosureKind, ty::PolyTraitPredicate<'tcx>)],
    ) -> Result<Option<(ClosureKind, ty::PolyTraitPredicate<'tcx>)>, String> {
        let tcx = self.tcx;
        let [first, others @ ..] = calls else { return Ok(None) };
        if others.is_empty() {
            return Ok(Some(*first));
        }
        let types = |(_, call): &(ClosureKind, ty::PolyTraitPredicate<'tcx>)| {
            let parameters = call.map_bound(|call| call.trait_ref.args.type_at(1));
            generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, parameters))
        };
        let of_call = |ty: Ty<'tcx>| {
            let mut count = 0;
            tcx.for_each_free_region(&ty, |lifetime| count += usize::from(matches!(lifetime.kind(), ty::ReLateParam(_))));
            count
        };
        let erased = |ty: Ty<'tcx>| tcx.erase_and_anonymize_regions(ty);
        let gets = types(first);
        if others.iter().any(|other| erased(types(other)) != erased(gets)) {
            return Err(format!("`{name}` is a closure that gets different things, and one of Blood's gets the same each time"));
        }
        let best = others.iter().fold(first, |best, other| if of_call(types(other)) > of_call(types(best)) { other } else { best });
        Ok(Some(*best))
    }

    /// `fn(A) -> R` for these.
    fn pointer_to(&self, parameters: ty::Binder<'tcx, Ty<'tcx>>, result: ty::Binder<'tcx, Ty<'tcx>>) -> Ty<'tcx> {
        let ty::Tuple(all) = *parameters.skip_binder().kind() else { return self.tcx.types.never };
        let signature = self.tcx.mk_fn_sig(all, result.skip_binder(), false, rustc_hir::Safety::Safe, rustc_abi::ExternAbi::Rust);
        Ty::new_fn_ptr(self.tcx, parameters.rebind(signature))
    }

    /// Whether `bound` holds if `pointer` is in the place of the closure `of`.
    fn is_of_pointer(&self, item: DefId, bound: ty::PolyTraitPredicate<'tcx>, of: Ty<'tcx>, pointer: Ty<'tcx>) -> bool {
        let tcx = self.tcx;
        let ty::Param(of) = of.kind() else { return false };
        let args = ty::GenericArgs::for_item(tcx, item, |p, _| if p.index == of.index { pointer.into() } else { tcx.mk_param_from_def(p) });
        let bound = tcx.instantiate_bound_regions_with_erased(ty::EarlyBinder::bind(bound).instantiate(tcx, args));
        let bound = tcx.erase_and_anonymize_regions(bound.trait_ref);
        generic::holds(tcx, generic::without_bounds(tcx), bound)
    }

    /// A closure with these types, free of the lifetimes that it has for each call.
    pub fn bound(
        &self,
        item: DefId,
        (kind, kept): (ClosureKind, Option<Kept>),
        parameters: ty::Binder<'tcx, Ty<'tcx>>,
        result: ty::Binder<'tcx, Ty<'tcx>>,
        is_async: bool,
    ) -> Bound<'tcx> {
        let tcx = self.tcx;
        let freed = |ty| generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, ty));
        let mut is_named = false;
        tcx.for_each_free_region(&result, |lifetime| is_named |= !lifetime.is_static());
        let (result, waits) = self.waited(is_async, freed(result));
        Bound { kind, kept, copies: Copies::None, is_named, is_by_trait: false, same: None, waits, parameters: freed(parameters), result }
    }
}
