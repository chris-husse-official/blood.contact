//! Traits that the crate itself implements for the values of Blood: `impl<const N: usize, const P: usize> Save for
//! crate::__blood_any::Any<N, P> where Self: Serialize`. A function with the bound `T: Save` then takes each value that has
//! what the `where` asks for: [`super::needs_of`] finds that as it does for any other `impl`.
//!
//! The crate may name the type there and nowhere else, with both numbers open. It is one type for all of Blood's, so safe
//! code that could write it down would have a `static` for it, and give a value of one type out as one of another.
//! What the code uses without asking for it is an error of rustc's, because [`super::declared`] has the traits for one size
//! only.

use super::stand::{MODULE, WRAPPERS, is_stand};
use rustc_hir::def::Res;
use rustc_hir::intravisit::{self, Visitor};
use rustc_hir::{self as hir, HirId, ItemKind};
use rustc_middle::hir::nested_filter;
use rustc_middle::ty::{self, TyCtxt};

const ELSEWHERE: &str = "the type that stands for a value of Blood is here only for `impl<const N: usize, const P: usize> \
     Trait for Any<N, P>`, and that code calls it `Self`: it is one type for all of Blood's, so whatever keeps one by this \
     name would give out a value of one type as one of another";

/// Whether the crate has such an `impl`. Reports each place that names one of the types in another way.
pub fn implements(tcx: TyCtxt<'_>) -> bool {
    let mut names = Names { tcx, found: false };
    tcx.hir_walk_toplevel_module(&mut names);
    names.found
}

struct Names<'tcx> {
    tcx: TyCtxt<'tcx>,
    found: bool,
}

impl Names<'_> {
    /// Whether it is an `impl` of a trait for one of the types, whatever its two numbers are.
    fn is_open(&self, item: &hir::Item<'_>) -> bool {
        let tcx = self.tcx;
        let item = item.owner_id.to_def_id();
        if !matches!(tcx.def_kind(item), rustc_hir::def::DefKind::Impl { of_trait: true }) {
            return false;
        }
        let ty::Adt(adt, args) = *tcx.type_of(item).instantiate_identity().kind() else { return false };
        is_stand(tcx, adt.did())
            && match (args.const_at(0).kind(), args.const_at(1).kind()) {
                (ty::ConstKind::Param(size), ty::ConstKind::Param(number)) => size != number,
                _ => false,
            }
    }
}

impl<'tcx> Visitor<'tcx> for Names<'tcx> {
    type NestedFilter = nested_filter::All;

    fn maybe_tcx(&mut self) -> TyCtxt<'tcx> {
        self.tcx
    }

    fn visit_item(&mut self, item: &'tcx hir::Item<'tcx>) {
        match item.kind {
            ItemKind::Mod(name, _) if [MODULE, WRAPPERS].contains(&name.as_str()) => {}
            ItemKind::Impl(of) if self.is_open(item) => {
                self.found = true;
                self.visit_generics(of.generics);
                if let Some(of) = of.of_trait {
                    self.visit_trait_ref(&of.trait_ref);
                }
                of.items.iter().for_each(|item| self.visit_nested_impl_item(*item));
            }
            _ => intravisit::walk_item(self, item),
        }
    }

    // What is brought into scope is found where it is used.
    fn visit_use(&mut self, _: &'tcx hir::UsePath<'tcx>, _: HirId) {}

    fn visit_path(&mut self, path: &hir::Path<'tcx>, _: HirId) {
        if let Res::Def(_, item) = path.res
            && is_stand(self.tcx, item)
        {
            self.tcx.dcx().span_err(path.span, ELSEWHERE);
        }
        intravisit::walk_path(self, path);
    }
}
