//! Closures that a closure of Blood's gets: `impl Fn(&dyn Fn(u64) -> u64)`. Rust's goes into a box with a name, as the result
//! `impl Fn(A) -> R` of a function does, and Blood has an object with the method `call`. It borrows, so it ends with the call.

use super::Given;
use crate::subset::{Collector, Refusal, object_path};
use rustc_middle::ty::{self, GenericArgs, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    /// How `ty` crosses, if it is a borrow of a closure.
    pub(super) fn given_to_call(&self, ty: Ty<'tcx>) -> Option<Result<Given, Refusal<'tcx>>> {
        let tcx = self.tcx;
        let ty::Ref(lifetime, of, mutability) = *ty.kind() else { return None };
        let ty::Dynamic(gives, _) = of.kind() else { return None };
        let kind = tcx.fn_trait_kind_from_def_id(gives.principal_def_id()?)?;
        if mutability.is_not() && kind != ty::ClosureKind::Fn {
            return None;
        }
        let plain = |bound: ty::PolyExistentialPredicate<'tcx>| tcx.erase_and_anonymize_regions(bound);
        let has: Vec<_> = gives.iter().map(plain).collect();
        let is_it = |ty: Ty<'tcx>| {
            let is_box = ty.ty_adt_def().is_some_and(|adt| adt.is_box());
            let held = self.held(ty).filter(|held| is_box && held.principal_def_id() == gives.principal_def_id());
            held.is_some_and(|held| held.iter().all(|bound| has.contains(&plain(bound))))
        };
        for t in self.types.iter().filter(|t| t.elements.is_empty()) {
            let Some(alias) = t.alias.filter(|_| is_it(t.ty(tcx))) else { continue };
            if tcx.generics_of(alias).count() != 1 {
                continue;
            }
            let boxed = tcx.type_of(alias).instantiate(tcx, GenericArgs::for_item(tcx, alias, |_, _| lifetime.into()));
            let path = object_path(&self.paths[&alias], 1, &[]).replace("'static", "'_");
            return Some(self.result(boxed).map(|shape| Given { shape, changed: None, taken: Vec::new(), put_into: Some(("rt::boxed::Box::new(".into(), format!(") as {path}"))) }));
        }
        let shown = of.to_string();
        let shown = shown.strip_prefix('(').and_then(|shown| shown.strip_suffix(')')).unwrap_or(&shown);
        let shown = shown.split(" + '").next().unwrap_or(shown);
        let why = format!(
            "is a closure of Rust's, which needs a name for Blood: with `#[blood::expose] pub type Name<'a> = Box<{shown} + 'a>;` it is an \
             object with the method `call`"
        );
        Some(Err(Refusal { ty, why: why.into() }))
    }
}
