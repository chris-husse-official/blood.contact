//! Parameters that take a closure: which ones Blood can fill, and what crosses when Rust calls it.
//!
//! These take one: `impl Fn(A) -> R`, `f: F` with such a bound for `F`, `&` or `&mut` of either, `&dyn Fn(A) -> R` and
//! `&mut dyn FnMut(A) -> R`. Blood lends the closure for the length of the call, so nothing in the signature may tie
//! its lifetime to anything else.

use super::{Collector, Refusal, STAYS, Shape, UNSUPPORTED};
use crate::borrows;
use crate::closures::{Answer, Closure, Given, Helped, Kind, fits};
use crate::erased;
use crate::generic;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, FnSig, GenericArgsRef, Ty};
use rustc_span::sym;

/// The type parameters of a function that stand for closures.
#[derive(Default)]
pub struct Bounds<'tcx> {
    /// By their number.
    known: Vec<(u32, Bound<'tcx>)>,
}

/// What a bound such as `Fn(A) -> R` says.
#[derive(Clone, Copy)]
pub struct Bound<'tcx> {
    kind: ClosureKind,
    /// A tuple.
    parameters: Ty<'tcx>,
    result: Ty<'tcx>,
}

type Found<'tcx> = Result<Closure, Refusal<'tcx>>;

const NAMED: &str = "is a closure whose arguments have a lifetime with a name: leave the lifetime out";
const LENDS: &str =
    "is a borrow that the closure gives, and Blood cannot promise to keep it: let it give a value of its own";
const OPEN: &str = "is a type that the caller chooses, and Blood has to know those of a closure: write a function for one type";
const THREADS: &str =
    "is a closure that other threads may call: Blood lends one to the thread of the call only";

impl<'tcx> Bounds<'tcx> {
    pub fn has(&self, index: u32) -> bool {
        self.known.iter().any(|(i, _)| *i == index)
    }

    /// The bounds of the function without those that say what its closures are.
    pub fn without(&self, bounds: Vec<ty::Clause<'tcx>>) -> Vec<ty::Clause<'tcx>> {
        let is_other = |bound: &ty::Clause<'tcx>| {
            let of = match bound.kind().skip_binder() {
                ty::ClauseKind::Trait(bound) => bound.self_ty(),
                ty::ClauseKind::Projection(bound) => bound.projection_term.self_ty(),
                _ => return true,
            };
            !parameter(of).is_some_and(|index| self.has(index))
        };
        bounds.into_iter().filter(is_other).collect()
    }
}

fn parameter(ty: Ty<'_>) -> Option<u32> {
    match ty.kind() {
        ty::Param(parameter) => Some(parameter.index),
        _ => None,
    }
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
            for bound in traits() {
                let is_auto = tcx.trait_is_auto(bound.def_id());
                let of_threads = is_auto
                    && (tcx.is_diagnostic_item(sym::Send, bound.def_id())
                        || tcx.is_lang_item(bound.def_id(), LangItem::Sync));
                if of_threads {
                    return Err(format!("`{name}` {THREADS}"));
                }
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
            for bound in &bounds {
                let ty::ClauseKind::TypeOutlives(ty::OutlivesPredicate(ty, lifetime)) =
                    bound.kind().skip_binder()
                else {
                    continue;
                };
                if of(ty) {
                    return Err(format!(
                        "`{name}` is a closure that has to live for `{lifetime}`, and Blood lends one for the call only"
                    ));
                }
            }
            let result = bounds.iter().filter_map(|b| b.as_projection_clause()).find(|b| {
                of(b.skip_binder().projection_term.self_ty())
                    && tcx.is_lang_item(b.item_def_id(), LangItem::FnOnceOutput)
            });
            let parameters = call.map_bound(|call| call.trait_ref.args.type_at(1));
            let result = result.and_then(|b| b.map_bound(|b| b.term.as_type()).transpose());
            let Some(result) = result else {
                return Err(format!(
                    "`{name}` is a closure that may give anything: say what, as in `Fn() -> u64`"
                ));
            };
            found.push((index, self.bound(item, kind, parameters, result)));
        }
        Ok(Bounds { known: found })
    }

    fn bound(
        &self,
        item: DefId,
        kind: ClosureKind,
        parameters: ty::Binder<'tcx, Ty<'tcx>>,
        result: ty::Binder<'tcx, Ty<'tcx>>,
    ) -> Bound<'tcx> {
        let tcx = self.tcx;
        let freed = |ty| generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, ty));
        Bound { kind, parameters: freed(parameters), result: freed(result) }
    }

    /// The closure that a parameter of the type `ty` takes, if it takes one.
    pub fn closure(&self, closures: &Bounds<'tcx>, item: DefId, ty: Ty<'tcx>) -> Option<Found<'tcx>> {
        let tcx = self.tcx;
        let (of, passed) = match *ty.kind() {
            ty::Ref(_, of, mutability) => (of, if mutability.is_mut() { "&mut " } else { "&" }),
            _ => (ty, ""),
        };
        if let Some(index) = parameter(of) {
            let (_, bound) = closures.known.iter().find(|(i, _)| *i == index)?;
            return Some(self.called(*bound, passed));
        }
        let refuse = |why: &'static str| Some(Err(Refusal { ty, why: why.into() }));
        match *of.kind() {
            ty::FnPtr(..) => refuse(
                "is a function pointer, which has no room for what a closure of Blood's captures: \
                                     take `impl Fn(..)` or `&dyn Fn(..)`",
            ),
            ty::Dynamic(bounds, _) => {
                let principal = bounds.principal()?;
                let kind = tcx.fn_trait_kind_from_def_id(principal.def_id())?;
                if passed.is_empty() {
                    return refuse(UNSUPPORTED);
                }
                if bounds.auto_traits().any(|item| {
                    tcx.is_diagnostic_item(sym::Send, item) || tcx.is_lang_item(item, LangItem::Sync)
                }) {
                    return refuse(THREADS);
                }
                let parameters = principal.map_bound(|principal| principal.args.type_at(0));
                // Of a type, unlike of a bound, the body may assume that it is a valid one.
                let mut is_named = false;
                tcx.for_each_free_region(&parameters, |_| is_named = true);
                if is_named {
                    return refuse(NAMED);
                }
                let result =
                    bounds.projection_bounds().next()?.map_bound(|b| b.term.as_type()).transpose()?;
                Some(self.called(self.bound(item, kind, parameters, result), passed))
            }
            _ => None,
        }
    }

    fn called(&self, bound: Bound<'tcx>, passed: &'static str) -> Found<'tcx> {
        let ty::Tuple(parameters) = *bound.parameters.kind() else {
            return Err(Refusal { ty: bound.parameters, why: UNSUPPORTED.into() });
        };
        for ty in parameters.iter().chain([bound.result]) {
            let is_open = |part: ty::GenericArg<'tcx>| {
                part.as_type()
                    .is_some_and(|ty| self.value(ty).is_some() || erased::parameter(self.tcx, ty).is_some())
            };
            if ty.walk().any(is_open) {
                return Err(Refusal { ty, why: OPEN.into() });
            }
        }
        let parameters = parameters.iter().map(|ty| self.given(ty)).collect::<Result<_, _>>()?;
        let (ok, error) = match *bound.result.kind() {
            ty::Adt(adt, args) if self.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
            _ => (bound.result, None),
        };
        let whole = |ty| match self.exposed_object(ty) {
            Some(path) => path,
            None => self.source(ty),
        };
        // An `Ok` or an `Err` that does not fit is written as a whole `Result`.
        let source = match error {
            Some(error) => format!("rt::result::Result<{}, {}>", whole(ok), whole(error)),
            None => whole(ok),
        };
        let answer = |ty: Ty<'tcx>| {
            if !borrows::lifetimes(self.tcx, ty).is_empty() {
                return Err(Refusal { ty, why: LENDS.into() });
            }
            let shape = self.parameter(ty)?;
            let put = (!fits(&shape, error.is_some()))
                .then(|| Helped { source: source.clone(), symbol: String::new() });
            Ok(Answer { shape, put })
        };
        let kind = match bound.kind {
            ClosureKind::Fn => Kind::Fn,
            ClosureKind::FnMut => Kind::FnMut,
            ClosureKind::FnOnce => Kind::FnOnce,
        };
        let (result, error) = (answer(ok)?, error.map(answer).transpose()?);
        Ok(Closure { kind, passed, parameters, result, error })
    }

    /// How an argument of a closure crosses: as a result does.
    fn given(&self, ty: Ty<'tcx>) -> Result<Given, Refusal<'tcx>> {
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && let Some(shape) = self.plain(to)
        {
            if shape.owns_buffer() {
                return Err(Refusal { ty, why: STAYS.into() });
            }
            let changed = Some(Helped { source: self.source(to), symbol: String::new() });
            return Ok(Given { shape, changed, taken: None });
        }
        let shape = self.result(ty)?;
        let value = shape.optional().unwrap_or(&shape);
        if shape.opaque().is_some() && !matches!(value, Shape::Object(_)) {
            let why = "holds an object next to other values: pass them to the closure one by one";
            return Err(Refusal { ty, why: why.into() });
        }
        Ok(Given { shape, changed: None, taken: None })
    }

    fn exposed_object(&self, ty: Ty<'tcx>) -> Option<String> {
        self.objects.get(&self.erased(ty)).map(|object| object.path.clone())
    }

    /// The signature with `()` for each closure, for the questions about what a result borrows. Refused if a lifetime
    /// links a closure to anything else.
    pub fn without_closures(
        &self,
        signature: FnSig<'tcx>,
        parameters: &[(String, Shape)],
    ) -> Result<FnSig<'tcx>, String> {
        let tcx = self.tcx;
        let is_closure = |i: usize| matches!(parameters[i].1, Shape::Closure(_));
        if !(0..parameters.len()).any(is_closure) {
            return Ok(signature);
        }
        let inputs = signature.inputs().iter().enumerate();
        let types = inputs.map(|(i, ty)| if is_closure(i) { tcx.types.unit } else { *ty });
        let types: Vec<_> = types.chain([signature.output()]).collect();
        let of_others: Vec<_> = types.iter().flat_map(|ty| borrows::lifetimes(tcx, *ty)).collect();
        for (i, ty) in signature.inputs().iter().enumerate().filter(|(i, _)| is_closure(*i)) {
            let own = borrows::lifetimes(tcx, *ty);
            if own.iter().any(|lifetime| lifetime.is_static()) {
                return Err(format!(
                    "the closure `{}` is lent for `'static`, and Blood lends one for the call only",
                    parameters[i].0
                ));
            }
            if let Some(lifetime) = own.iter().find(|lifetime| of_others.contains(lifetime)) {
                return Err(format!(
                    "the lifetime `{lifetime}` of the closure `{}` stands in another type, too, and Blood lends a \
                     closure for the call only: leave it out",
                    parameters[i].0
                ));
            }
        }
        Ok(FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature })
    }
}
