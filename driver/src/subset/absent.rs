//! What a type of an import has in Rust and that no other part of the collector meets: constants, and the methods of an
//! `impl` that is not for this form of the type.

use super::instances::Offered;
use super::{Collector, Skipped, is_internal};
use crate::erased::{self, Needs};
use crate::generic;
use crate::marks::ExposedType;
use crate::reasons;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClauseKind};
use std::collections::BTreeSet;

impl<'tcx> Collector<'_, 'tcx> {
    /// The public items of the type that are not among the methods that it `offers`, with the reason of each.
    pub(super) fn absent(&self, t: &ExposedType, offers: &[Offered<'tcx>]) -> Vec<Skipped> {
        let tcx = self.tcx;
        let mut seen: BTreeSet<_> = offers.iter().map(|some| some.method.name()).collect();
        let mut found = Vec::new();
        for of in tcx.inherent_impls(t.item) {
            for item in tcx.associated_items(*of).in_definition_order() {
                if item.opt_name().is_none() || !tcx.visibility(item.def_id).is_public() || is_internal(tcx, item) {
                    continue;
                }
                let reason = match tcx.def_kind(item.def_id) {
                    DefKind::AssocConst { .. } => reasons::CONSTANT.into(),
                    // Each `NonZero` is a type of its own, and has nothing of the others.
                    DefKind::AssocFn if crate::reader::is_of_std(tcx, t.item) => continue,
                    DefKind::AssocFn if generic::arguments(tcx, t, item.def_id).is_none() => self.why_absent(t, *of),
                    _ => continue,
                };
                if seen.insert(item.name()) {
                    found.push(Skipped::new(format!("{}::{}", t.name, item.name()), reason));
                }
            }
        }
        found
    }

    /// Why the `impl` is not one for the type: it asks for more of a parameter, or it is for another form.
    fn why_absent(&self, t: &ExposedType, of: DefId) -> String {
        let tcx = self.tcx;
        let for_type = tcx.type_of(of).instantiate_identity();
        let has = self.elements.get(&t.name).cloned().unwrap_or_default();
        if let ty::Adt(_, args) = for_type.kind() {
            let types: Vec<_> = args.types().collect();
            let mut missing = Needs::new();
            for bound in tcx.predicates_of(of).instantiate_identity(tcx).predicates {
                let ClauseKind::Trait(bound) = bound.kind().skip_binder() else { continue };
                let Some(p) = types.iter().position(|ty| *ty == bound.self_ty()) else { continue };
                let need = erased::known(tcx, bound.def_id()).map(|need| (p, need));
                missing.extend(need.filter(|(p, _)| *p < t.elements.len()).filter(|need| !has.contains(need)));
            }
            if let Some((p, _)) = missing.first() {
                return reasons::not_asked(
                    t.name.as_str(),
                    t.elements[*p],
                    &super::elements::spelled(&missing, *p, &t.elements),
                    &super::elements::spelled(&has, *p, &t.elements),
                    false,
                );
            }
        }
        format!("is there for `{for_type}` only")
    }
}
