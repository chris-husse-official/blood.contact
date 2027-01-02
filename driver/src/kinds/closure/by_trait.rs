//! Parameters with a bound that is none of `Fn`, and that a closure has all the same: `R: Replacer`, where the crate has an
//! `impl<F: FnMut(&str) -> String> Replacer for F`. What that `impl` asks of its `F` is what the closure has to be.
//!
//! A mark picks a closure where something else would do as well: `with = [replace(R = FnMut)]`.

use super::Annotated;
use super::waits::Waits;
use super::bounds::{call_kind, parameter};
use crate::erased;
use crate::subset::{Choice, Collector};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Clause, GenericArg, GenericArgs, GenericArgsRef, Ty, TyCtxt, TypeVisitableExt, Upcast};
use rustc_span::{Symbol, sym};
use std::collections::BTreeMap;

/// What a mark calls a closure.
pub const MARKS: [&str; 3] = ["Fn", "FnMut", "FnOnce"];

/// An `impl` that asks for another trait with such an `impl` is followed up to here.
const DEPTH: usize = 4;

/// Whether the name in a mark stands for a closure, and not for a type.
pub fn is_mark(name: Symbol) -> bool {
    MARKS.contains(&name.as_str())
}

impl<'tcx> Collector<'_, 'tcx> {
    /// `bounds` with those of the `impl` in the place of each bound of `of` that holds for closures because of one.
    pub(super) fn seen_through(&self, of: Ty<'tcx>, bounds: Vec<Clause<'tcx>>) -> Vec<Clause<'tcx>> {
        let mut found = Vec::new();
        let mut left: Vec<_> = bounds.into_iter().rev().map(|bound| (bound, 0)).collect();
        while let Some((bound, depth)) = left.pop() {
            match self.behind(of, bound).filter(|_| depth < DEPTH) {
                Some(more) => left.extend(more.into_iter().rev().map(|bound| (bound, depth + 1))),
                None => found.push(bound),
            }
        }
        found
    }

    /// What the only `impl` of a trait for everything asks of `of`, if `bound` is for that trait.
    fn behind(&self, of: Ty<'tcx>, bound: Clause<'tcx>) -> Option<Vec<Clause<'tcx>>> {
        let tcx = self.tcx;
        let bound = bound.as_trait_clause()?.skip_binder();
        let trait_ = bound.def_id();
        if bound.self_ty() != of || tcx.trait_is_auto(trait_) || tcx.as_lang_item(trait_).is_some() {
            return None;
        }
        let fitting = tcx.trait_impls_of(trait_).blanket_impls().iter();
        let mut fitting = fitting.filter_map(|by| self.arguments_of(*by, bound.trait_ref.args).map(|args| (*by, args)));
        let ((by, args), None) = (fitting.next()?, fitting.next()) else { return None };
        let all = tcx.predicates_of(by).instantiate(tcx, args).predicates;
        Some(all.into_iter().map(|bound| called_itself(tcx, of, bound)).collect())
    }

    /// The parameters with which the `impl` is one for a trait with the arguments `of_trait`. What these leave open is a text,
    /// or nothing where no bound says what it has to be.
    fn arguments_of(&self, by: DefId, of_trait: GenericArgsRef<'tcx>) -> Option<GenericArgsRef<'tcx>> {
        let tcx = self.tcx;
        let pattern = tcx.impl_opt_trait_ref(by)?.instantiate_identity().args;
        let mut found = Found::default();
        if !pattern.iter().zip(of_trait).all(|(pattern, is)| found.fits(pattern, is)) {
            return None;
        }
        let args = GenericArgs::for_item(tcx, by, |p, _| match (found.of.get(&p.index), &p.kind) {
            (Some(is), _) => *is,
            (None, ty::GenericParamDefKind::Lifetime) => tcx.lifetimes.re_erased.into(),
            (None, ty::GenericParamDefKind::Type { .. }) => self.asked(by, p.index).into(),
            (None, ty::GenericParamDefKind::Const { .. }) => tcx.mk_param_from_def(p),
        });
        erased::holds_for_closure(tcx, by, args).then_some(args)
    }

    /// What a closure gives where the `impl` has a parameter for it: what a bound names, as `T: AsRef<[u8]>`, and else a text.
    fn asked(&self, by: DefId, index: u32) -> Ty<'tcx> {
        let tcx = self.tcx;
        let string = tcx.type_of(tcx.lang_items().string().expect("there is one")).instantiate_identity();
        let bounds = tcx.predicates_of(by).predicates.iter().filter_map(|(bound, _)| bound.as_trait_clause());
        let bounds = bounds.map(|bound| bound.skip_binder()).filter(|bound| bound.self_ty().is_param(index));
        let mut bounds = bounds.filter(|bound| !tcx.is_lang_item(bound.def_id(), LangItem::Sized)).peekable();
        if bounds.peek().is_none() {
            return tcx.types.unit;
        }
        let named = bounds.filter_map(|bound| {
            let is = |name| tcx.is_diagnostic_item(name, bound.def_id());
            let target = bound.trait_ref.args.types().nth(1)?;
            match *target.kind() {
                _ if is(sym::Into) => Some(target),
                ty::Slice(of) if is(sym::AsRef) || is(sym::Borrow) => self.list_of(of),
                _ => None,
            }
        });
        named.filter(|ty| !ty.has_param()).next().unwrap_or(string)
    }

    /// Whether the parameter number `index` of `item` can be a closure by the trait of a bound, where `choice` says what others are.
    pub fn can_be_closure(&self, item: DefId, index: u32, choice: &Choice<'tcx>) -> bool {
        let tcx = self.tcx;
        let args = GenericArgs::for_item(tcx, item, |p, _| {
            let chosen = choice.iter().find(|(of, _)| *of == p.index && p.index != index);
            chosen.map_or_else(|| tcx.mk_param_from_def(p), |(_, is)| *is)
        });
        let bounds = tcx.predicates_of(item).instantiate(tcx, args).predicates;
        let Some(of) = bounds.iter().find_map(|bound| {
            let of = bound.as_trait_clause()?.skip_binder().self_ty();
            (parameter(of) == Some(index)).then_some(of)
        }) else {
            return false;
        };
        self.seen_through(of, bounds).iter().filter_map(|bound| bound.as_trait_clause()).any(|bound| {
            bound.self_ty().skip_binder() == of && call_kind(tcx, bound.def_id()).is_some()
        })
    }

    /// The parameters that can be closures by a trait, and that `choice` says nothing about: each stays what it is.
    pub fn closures_by_trait(&self, item: DefId, choice: &Choice<'tcx>) -> Choice<'tcx> {
        let tcx = self.tcx;
        let own = tcx.generics_of(item).own_params.iter();
        let is_open = |p: &&ty::GenericParamDef| {
            matches!(p.kind, ty::GenericParamDefKind::Type { .. })
                && !choice.iter().any(|(of, _)| *of == p.index)
                && !super::bounds::is_one(tcx, item, p.index)
        };
        own.filter(is_open)
            .filter(|p| self.can_be_closure(item, p.index, choice))
            .map(|p| (p.index, tcx.mk_param_from_def(p)))
            .collect()
    }

    /// The types of such a closure as a wrapper writes them: without a bound that says them, the compiler would take the
    /// lifetimes in them for those of one call.
    pub(super) fn annotated(&self, parameters: &[Ty<'tcx>], result: Ty<'tcx>, waits: Option<Waits>) -> Annotated {
        let source = |ty: Ty<'tcx>| self.source(ty).replace("&'static ", "&").replace("'static", "'_");
        let parameters = parameters.iter().map(|ty| source(*ty)).collect();
        let gives = self.source(result);
        let result = match waits {
            None | Some(Waits::Itself) => gives,
            Some(Waits::Ready) => format!("rt::future::Ready<{gives}>"),
            Some(Waits::Boxed) => format!("rt::pin::Pin<rt::boxed::Box<dyn rt::future::Future<Output = {gives}> + Send>>"),
        };
        Annotated { parameters, result, held: None, is_c: false }
    }
}

/// `&mut F: FnMut(A)` as `F: FnMut(A)`, and `&F: Fn(A)` as `F: Fn(A)`, for the closure `of`: the one holds because of the other.
fn called_itself<'tcx>(tcx: TyCtxt<'tcx>, of: Ty<'tcx>, bound: Clause<'tcx>) -> Clause<'tcx> {
    let args = match bound.kind().skip_binder() {
        ty::ClauseKind::Trait(bound) if tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some() => bound.trait_ref.args,
        ty::ClauseKind::Projection(bound) if tcx.is_lang_item(bound.projection_term.def_id, LangItem::FnOnceOutput) => bound.projection_term.args,
        _ => return bound,
    };
    let kind = match *args.type_at(0).kind() {
        ty::Ref(_, to, mutability) if to == of => if mutability.is_mut() { ty::ClosureKind::FnMut } else { ty::ClosureKind::Fn },
        _ => return bound,
    };
    let of = [of.into(), args[1]];
    bound.kind().map_bound(|bound| match bound {
        ty::ClauseKind::Trait(bound) => {
            // `&mut F: FnOnce()` asks for no less than the way to call it that it has.
            let trait_ = tcx.fn_trait_kind_to_def_id(kind).expect("it is there, as another is");
            ty::ClauseKind::Trait(ty::TraitPredicate { trait_ref: ty::TraitRef::new(tcx, trait_, of), ..bound })
        }
        ty::ClauseKind::Projection(bound) => {
            let projection_term = ty::AliasTerm::new(tcx, bound.projection_term.def_id, of);
            ty::ClauseKind::Projection(ty::ProjectionPredicate { projection_term, ..bound })
        }
        other => other,
    }).upcast(tcx)
}

/// What the parameters in a type stand for, where another type is the same but for these.
#[derive(Default)]
pub(super) struct Found<'tcx> {
    pub of: BTreeMap<u32, GenericArg<'tcx>>,
}

impl<'tcx> Found<'tcx> {
    /// Whether `is` is `pattern` with something for each parameter.
    pub fn fits(&mut self, pattern: GenericArg<'tcx>, is: GenericArg<'tcx>) -> bool {
        self.fits_but(pattern, is, &mut |_, _| false)
    }

    /// The same, where `but` may take a pair of types for itself.
    pub fn fits_but(
        &mut self,
        pattern: GenericArg<'tcx>,
        is: GenericArg<'tcx>,
        but: &mut dyn FnMut(Ty<'tcx>, Ty<'tcx>) -> bool,
    ) -> bool {
        if let (Some(pattern), Some(given)) = (pattern.as_region(), is.as_region()) {
            // One for any call, in the type of a function.
            if let (ty::ReBound(_, a), ty::ReBound(_, b)) = (pattern.kind(), given.kind()) {
                return a.var == b.var;
            }
            if pattern.is_bound() || given.is_bound() {
                return false;
            }
            if let ty::ReEarlyParam(p) = pattern.kind() {
                self.of.entry(p.index).or_insert(is);
            }
            return true;
        }
        let (Some(a), Some(b)) = (pattern.as_type(), is.as_type()) else { return pattern == is };
        if but(a, b) {
            return true;
        }
        // What the closure gives by another of its traits, as `impl<F: Run> Start<F::Out> for F`. The compiler sees it of the real one.
        if matches!(a.kind(), ty::Alias(ty::Projection, of) if matches!(of.self_ty().kind(), ty::Param(_))) {
            return true;
        }
        if let ty::Param(p) = a.kind() {
            // What is for any call has no type that a parameter could be.
            return !is.has_escaping_bound_vars() && *self.of.entry(p.index).or_insert(is) == is;
        }
        let mut both = |a: Ty<'tcx>, b: Ty<'tcx>| self.fits_but(a.into(), b.into(), but);
        match (a.kind(), b.kind()) {
            (ty::Adt(of_a, a), ty::Adt(of_b, b)) => {
                of_a == of_b && a.iter().zip(b.iter()).all(|(a, b)| self.fits_but(a, b, but))
            }
            (ty::Ref(_, a, m), ty::Ref(_, b, n)) => m == n && both(*a, *b),
            (ty::Slice(a), ty::Slice(b)) => both(*a, *b),
            (ty::Array(a, m), ty::Array(b, n)) => m == n && both(*a, *b),
            (ty::Tuple(a), ty::Tuple(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| both(a, b)),
            (ty::FnPtr(a, of_a), ty::FnPtr(b, of_b)) => {
                let (all_a, all_b) = (a.skip_binder().inputs_and_output, b.skip_binder().inputs_and_output);
                of_a == of_b && a.bound_vars().len() == b.bound_vars().len() && all_a.len() == all_b.len() && all_a.iter().zip(all_b.iter()).all(|(a, b)| both(a, b))
            }
            _ => a == b,
        }
    }
}
