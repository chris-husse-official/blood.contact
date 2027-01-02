//! Closures that give a future: `Fn(u64) -> impl Future<Output = u8>`, `AsyncFn(u64) -> u8`, `Fn(u64) -> BoxFuture<u8>`. A function of
//! Blood's waits by itself, so Blood's closure is an ordinary one, which gives what the future would. It runs when Rust calls it,
//! and Rust gets a future that is ready.
//!
//! A parameter that is a future, `impl Future<Output = u8>`, takes a closure without arguments, which runs when Rust asks for the value.
//!
//! The thread waits meanwhile. So a closure that calls an `async` function of the crate needs a `block_on` that can run inside of itself.

use super::bounds::{call_kind, is_one};
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClauseKind, Ty, TyCtxt};

/// How a future is made of what the closure gives: what stands before and after it, and the type of both.
#[derive(Clone, Copy, PartialEq)]
pub enum Waits {
    /// A `Ready<T>`, which the driver has picked.
    Ready,
    /// `Pin<Box<dyn Future<Output = T>>>`
    Boxed,
    /// The parameter is the future: nothing is called before somebody waits for it.
    Itself,
}

impl Waits {
    /// What stands around the answer.
    pub fn around(self) -> (&'static str, &'static str) {
        match self {
            Waits::Ready => ("rt::future::ready(", ")"),
            Waits::Boxed => ("rt::boxed::Box::pin(rt::future::ready(", "))"),
            Waits::Itself => ("", ""),
        }
    }
}

/// `std::future::Ready`. The compiler has no name of its own for it, but for the trait that stands next to it.
fn ready(tcx: TyCtxt<'_>) -> Option<DefId> {
    let module = tcx.opt_parent(tcx.opt_parent(tcx.lang_items().future_trait()?)?)?;
    let all = tcx.module_children(module).iter().filter_map(|child| child.res.opt_def_id());
    all.into_iter().find(|item| tcx.opt_item_name(*item).is_some_and(|name| name.as_str() == "Ready"))
}

/// Whether a closure that `item` takes gives `p`, as a whole or as a part.
pub fn is_given(tcx: TyCtxt<'_>, item: DefId, p: u32) -> bool {
    tcx.predicates_of(item).predicates.iter().any(|(bound, _)| {
        let Some(of) = bound.as_projection_clause() else { return false };
        let of = of.skip_binder();
        let is_of_closure = matches!(of.self_ty().kind(), ty::Param(f) if is_one(tcx, item, f.index));
        is_of_closure && of.term.walk().filter_map(|part| part.as_type()).any(|ty| ty.is_param(p))
    })
}

/// Whether `p` is a future that `item` takes itself, and says what it gives.
pub fn is_taken(tcx: TyCtxt<'_>, item: DefId, p: u32) -> bool {
    let bounds = tcx.predicates_of(item).predicates.iter().filter_map(|(bound, _)| bound.as_projection_clause());
    let mut bounds = bounds.filter(|bound| tcx.is_lang_item(bound.item_def_id(), LangItem::FutureOutput));
    let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
    bounds.any(|bound| bound.skip_binder().self_ty().is_param(p)) && inputs.iter().any(|ty| ty.is_param(p))
}

/// Whether `p` is a future that `item` takes itself, and the caller says what it gives: `spawn<F: Future>(future: F) -> Task<F::Output>`.
/// For Blood that is a type parameter, and `F` is a `Ready` of it until a closure stands for it.
pub fn is_open(tcx: TyCtxt<'_>, item: DefId, p: u32) -> bool {
    let bounds = tcx.predicates_of(item).predicates;
    let is_future = |bound: &ty::Clause<'_>| {
        bound.as_trait_clause().is_some_and(|of| tcx.is_lang_item(of.def_id(), LangItem::Future) && of.skip_binder().self_ty().is_param(p))
    };
    let is_said = |bound: &ty::Clause<'_>| {
        bound.as_projection_clause().is_some_and(|of| tcx.is_lang_item(of.item_def_id(), LangItem::FutureOutput) && of.skip_binder().self_ty().is_param(p))
    };
    tcx.def_kind(item).is_fn_like()
        && bounds.iter().any(|(bound, _)| is_future(bound))
        && !bounds.iter().any(|(bound, _)| is_said(bound))
        && tcx.fn_sig(item).instantiate_identity().skip_binder().inputs().iter().any(|ty| ty.is_param(p))
}

/// Whether `item` asks that `p` is a future that a closure gives.
pub fn is_future(tcx: TyCtxt<'_>, item: DefId, p: u32) -> bool {
    let bounds = tcx.predicates_of(item).predicates.iter().filter_map(|(bound, _)| bound.as_projection_clause());
    let mut bounds = bounds.filter(|bound| tcx.is_lang_item(bound.item_def_id(), LangItem::FutureOutput));
    bounds.any(|bound| bound.skip_binder().self_ty().is_param(p)) && is_given(tcx, item, p)
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The future for a parameter with the bound `of`, if that says what it gives.
    pub fn ready_future(&self, bound: ClauseKind<'tcx>) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        let ClauseKind::Projection(of) = bound else { return None };
        if !tcx.is_lang_item(of.def_id(), LangItem::FutureOutput) {
            return None;
        }
        self.ready_with(of.term.as_type()?)
    }

    /// `Ready<of>`
    pub fn ready_with(&self, of: Ty<'tcx>) -> Option<Ty<'tcx>> {
        Some(Ty::new_adt(self.tcx, self.tcx.adt_def(ready(self.tcx)?), self.tcx.mk_args(&[of.into()])))
    }

    /// What is in a `Ready`.
    pub(super) fn in_ready(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        match ty.kind() {
            ty::Adt(adt, args) if Some(adt.did()) == ready(self.tcx) => Some(args.type_at(0)),
            _ => None,
        }
    }

    /// What the future `ty` gives, if a closure of Blood's can give one. `is_async`: for the trait `AsyncFn`, whose answer is what
    /// its future gives.
    pub(super) fn waited(&self, is_async: bool, ty: Ty<'tcx>) -> (Ty<'tcx>, Option<Waits>) {
        let tcx = self.tcx;
        if is_async {
            return (ty, Some(Waits::Ready));
        }
        let ty::Adt(adt, args) = *ty.kind() else { return (ty, None) };
        if Some(adt.did()) == ready(tcx) {
            return (args.type_at(0), Some(Waits::Ready));
        }
        let boxed = || {
            if !tcx.is_lang_item(adt.did(), LangItem::Pin) {
                return None;
            }
            let of = args.type_at(0).boxed_ty()?;
            let ty::Dynamic(bounds, _) = of.kind() else { return None };
            if !tcx.is_lang_item(bounds.principal_def_id()?, LangItem::Future) {
                return None;
            }
            bounds.projection_bounds().next()?.skip_binder().term.as_type()
        };
        boxed().map_or((ty, None), |gives| (gives, Some(Waits::Boxed)))
    }
}

/// Whether the trait is one of `AsyncFn`, `AsyncFnMut` and `AsyncFnOnce`.
pub(super) fn is_async(tcx: TyCtxt<'_>, trait_: DefId) -> bool {
    call_kind(tcx, trait_).is_some() && tcx.fn_trait_kind_from_def_id(trait_).is_none()
}
