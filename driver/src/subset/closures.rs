//! Parameters that take a closure: which ones Blood can fill, and what crosses when Rust calls it.
//!
//! These take one: `impl Fn(A) -> R`, `f: F` with such a bound for `F`, `&` or `&mut` of either, `&dyn Fn(A) -> R` and
//! `&mut dyn FnMut(A) -> R`. Blood lends the closure for the length of the call, so nothing in the signature may tie
//! its lifetime to anything else.

use super::{Collector, Refusal, STAYS, Shape, UNSUPPORTED};
use crate::borrows;
use crate::closures::{Answer, Closure, Given, Helped, Kept, Kind, fits};
use crate::erased::{self, Parameter};
use crate::generic;
use crate::wrappers::takes;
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
    kept: Option<Kept>,
    is_copied: bool,
    /// A tuple.
    parameters: Ty<'tcx>,
    result: Ty<'tcx>,
}

type Found<'tcx> = Result<Closure, Refusal<'tcx>>;

const NAMED: &str = "is a closure whose arguments have a lifetime with a name: leave the lifetime out";
const LENDS: &str =
    "is a borrow that the closure gives, and Blood cannot promise to keep it: let it give a value of its own";
const PART: &str = "has a value of Blood in it that stays in Rust: pass a `&mut` of that value itself";
const OPEN: &str = "is a type that the caller chooses, and Blood has to know those of a closure: write a function for one type";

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

    /// Whether the type stands for a closure that Rust gets for the time of the call only.
    pub fn is_lent(&self, ty: Ty<'tcx>) -> bool {
        parameter(ty)
            .is_some_and(|index| self.known.iter().any(|(i, bound)| *i == index && bound.kept.is_none()))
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
            let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
            if inputs.iter().filter(|ty| of(ty.peel_refs())).count() > 1 {
                return Err(format!(
                    "`{name}` is the type of several closures, and each of Blood's has one of its own: give each \
                     parameter a type parameter of its own"
                ));
            }
            if !inputs.iter().flat_map(|ty| ty.walk()).any(|part| part.as_type().is_some_and(of)) {
                return Err(format!(
                    "`{name}` is a closure that no parameter takes, so Blood cannot say which: leave it out"
                ));
            }
            let mut kept = None;
            for bound in traits() {
                let is_auto = tcx.trait_is_auto(bound.def_id());
                self.keep(&mut kept, bound.def_id());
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
                if let ty::ClauseKind::TypeOutlives(ty::OutlivesPredicate(ty, _)) = bound.kind().skip_binder()
                    && of(ty)
                {
                    kept.get_or_insert_default();
                }
            }
            let has = |item| traits().any(|bound| tcx.is_lang_item(bound.def_id(), item));
            // Bounds that say so in passing, such as `Option<F>: Clone`, are refused with all others.
            let is_copied = has(LangItem::Clone) || has(LangItem::Copy);
            if let Some(kept) = &mut kept {
                if has(LangItem::Copy) || has(LangItem::Clone) && kind != ClosureKind::Fn {
                    return Err(format!(
                        "`{name}` is a closure that Rust may keep and copy, and Blood's state for one exists once: \
                         only a `Fn() + Clone` can share it"
                    ));
                }
                kept.clone = has(LangItem::Clone);
                // Two of them can run at once if one of them can go to another thread.
                kept.sync |= kept.clone && kept.send;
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
            found.push((index, Bound { is_copied, ..self.bound(item, (kind, kept), parameters, result) }));
        }
        Ok(Bounds { known: found })
    }

    /// Notes what the auto trait `item` lets Rust do with a closure, if it is one about threads.
    fn keep(&self, kept: &mut Option<Kept>, item: DefId) {
        if self.tcx.is_diagnostic_item(sym::Send, item) {
            kept.get_or_insert_default().send = true;
        } else if self.tcx.is_lang_item(item, LangItem::Sync) {
            kept.get_or_insert_default().sync = true;
        }
    }

    fn bound(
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

    /// The closure that a parameter of the type `ty` takes, if it takes one.
    pub fn closure(&self, closures: &Bounds<'tcx>, item: DefId, ty: Ty<'tcx>) -> Option<Found<'tcx>> {
        let tcx = self.tcx;
        let (of, passed) = match *ty.kind() {
            ty::Ref(_, of, mutability) => (of, (if mutability.is_mut() { "&mut " } else { "&" }, "")),
            // The allocator has no parameter of its own in a signature.
            ty::Adt(adt, args) => match self.pointer(adt) {
                Some(new) if matches!(args.type_at(0).kind(), ty::Dynamic(..)) => {
                    (args.type_at(0), (new, ")"))
                }
                _ => (ty, ("", "")),
            },
            _ => (ty, ("", "")),
        };
        let is_lent = ty.is_ref();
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
                if passed.0.is_empty() {
                    return refuse(UNSUPPORTED);
                }
                let mut kept = (!is_lent).then(Kept::default);
                bounds.auto_traits().for_each(|item| self.keep(&mut kept, item));
                let parameters = principal.map_bound(|principal| principal.args.type_at(0));
                // Of a type, unlike of a bound, the body may assume that it is a valid one.
                let mut is_named = false;
                tcx.for_each_free_region(&parameters, |_| is_named = true);
                if is_named {
                    return refuse(NAMED);
                }
                let result =
                    bounds.projection_bounds().next()?.map_bound(|b| b.term.as_type()).transpose()?;
                Some(self.called(self.bound(item, (kind, kept), parameters, result), passed))
            }
            _ => None,
        }
    }

    /// How a pointer that owns a closure is made.
    fn pointer(&self, adt: ty::AdtDef<'tcx>) -> Option<&'static str> {
        let is = |name| self.tcx.is_diagnostic_item(name, adt.did());
        if adt.is_box() {
            Some("rt::boxed::Box::new(")
        } else if is(sym::Arc) {
            Some("rt::sync::Arc::new(")
        } else if is(sym::Rc) {
            Some("rt::rc::Rc::new(")
        } else {
            None
        }
    }

    fn called(&self, bound: Bound<'tcx>, passed: (&'static str, &'static str)) -> Found<'tcx> {
        let ty::Tuple(parameters) = *bound.parameters.kind() else {
            return Err(Refusal { ty: bound.parameters, why: UNSUPPORTED.into() });
        };
        for ty in parameters.iter().chain([bound.result]) {
            let is_open =
                |part: ty::GenericArg<'tcx>| part.as_type().is_some_and(|ty| self.value(ty).is_some());
            if ty.walk().any(is_open) {
                return Err(Refusal { ty, why: OPEN.into() });
            }
        }
        let parameters = parameters.iter().map(|ty| self.given(ty)).collect::<Result<_, _>>()?;
        let (ok, error) = match *bound.result.kind() {
            ty::Adt(adt, args) if self.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
            _ => (bound.result, None),
        };
        let answer = |ty: Ty<'tcx>| {
            if !borrows::lifetimes(self.tcx, ty).is_empty() {
                return Err(Refusal { ty, why: LENDS.into() });
            }
            let shape = self.parameter(ty)?;
            let in_room = shape.holds_element();
            let put = (!in_room && !fits(&shape, error.is_some()))
                .then(|| Helped { source: self.source(ty), symbol: String::new() });
            Ok(Answer { shape, put, in_room })
        };
        let kind = match bound.kind {
            ClosureKind::Fn => Kind::Fn,
            ClosureKind::FnMut => Kind::FnMut,
            ClosureKind::FnOnce => Kind::FnOnce,
        };
        let whole =
            error.map(|error| format!("rt::result::Result<{}, {}>", self.source(ok), self.source(error)));
        let (result, error) = (answer(ok)?, error.map(answer).transpose()?);
        let (kept, is_copied) = (bound.kept, bound.is_copied);
        let mut closure = Closure { kind, kept, is_copied, passed, parameters, result, error };
        // An `Ok` or an `Err` that does not fit is written as a whole `Result`.
        if let Some(whole) = whole.filter(|_| !closure.is_parted()) {
            let answers = [&mut closure.result].into_iter().chain(&mut closure.error);
            answers.filter_map(|answer| answer.put.as_mut()).for_each(|put| put.source = whole.clone());
        }
        Ok(closure)
    }

    /// Refuses a closure that Rust may keep and give a value to that Rust makes: that could be at a time when nobody
    /// knows for which type of Blood it is, or while another function says so for its own.
    pub fn check_made(&self, parameters: &[(String, Shape)], elements: &[Parameter]) -> Result<(), String> {
        for (name, shape) in parameters {
            let Shape::Closure(closure) = shape else { continue };
            let gets = |p| closure.parameters.iter().any(|given| takes(&given.shape, p));
            let made = elements.iter().enumerate().find(|(p, element)| element.is_made() && gets(*p));
            if let (Some(_), Some((_, element))) = (closure.kept, made) {
                return Err(format!(
                    "Rust can make values of the type `{}`, and may keep the closure `{name}`, which gets some: \
                     then nobody would know for which type of Blood one is made. Write a function for one type",
                    element.name
                ));
            }
        }
        Ok(())
    }

    /// How an argument of a closure crosses: as a result does.
    fn given(&self, ty: Ty<'tcx>) -> Result<Given, Refusal<'tcx>> {
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && erased::parameter(self.tcx, to).is_some()
        {
            return Ok(Given { shape: self.shape(ty)?, changed: None, taken: None });
        }
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && let Some(shape) = self.plain(to)
        {
            if shape.owns_buffer() {
                return Err(Refusal { ty, why: STAYS.into() });
            }
            if shape.holds_element() {
                return Err(Refusal { ty, why: PART.into() });
            }
            let changed = Some(Helped { source: self.source(to), symbol: String::new() });
            return Ok(Given { shape, changed, taken: None });
        }
        let shape = self.result(ty)?;
        if shape.has_places() {
            let why = "is a `&mut` slice, or has one in it, which Blood gets as a result only: pass the elements to the closure one by one";
            return Err(Refusal { ty, why: why.into() });
        }
        let value = shape.optional().unwrap_or(&shape);
        if shape.opaque().is_some() && !matches!(value, Shape::Object(_)) {
            let why = "holds an object next to other values: pass them to the closure one by one";
            return Err(Refusal { ty, why: why.into() });
        }
        Ok(Given { shape, changed: None, taken: None })
    }

    /// The signature with `()` for each closure, for the questions about what a result borrows. Refused if a lifetime
    /// links a closure to another parameter or to what the call `gives` in the end.
    pub fn without_closures(
        &self,
        signature: FnSig<'tcx>,
        gives: Ty<'tcx>,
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
        // A future ends with the call, and only what it gives comes to Blood.
        let of_others: Vec<_> = types[..parameters.len()]
            .iter()
            .chain([&gives])
            .flat_map(|ty| borrows::lifetimes(tcx, *ty))
            .collect();
        // The lifetime of one that owns all it has says nothing about another.
        let is_owned = |ty: Ty<'tcx>, i: usize| {
            !ty.is_ref() && matches!(&parameters[i].1, Shape::Closure(closure) if closure.kept.is_some())
        };
        let lent =
            signature.inputs().iter().enumerate().filter(|(i, ty)| is_closure(*i) && !is_owned(**ty, *i));
        for (i, ty) in lent {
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
