//! Types that cross as another one, which a mark names with `as`, and the types of other crates that the streams need an
//! implementation for.

use super::maps::no_hasher;
use super::types::{Added, Data, Foreign, NotData};
use crate::marks::StandIn;
use crate::subset::{Collector, UNSUPPORTED};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{self, Ty, TypingEnv};
use rustc_span::sym;
use rustc_trait_selection::infer::InferCtxtExt;
use std::collections::HashSet;

impl<'tcx> Collector<'_, 'tcx> {
    /// The mark that says that the type crosses as another one.
    pub fn stand_in(&self, ty: Ty<'tcx>) -> Option<&StandIn> {
        let ty = self.erased(ty);
        self.stand_ins.iter().find(|s| s.theirs(self.tcx) == ty)
    }

    /// A type that crosses as the one that `stand_in` names.
    pub fn look_stand_in(
        &self,
        ty: Ty<'tcx>,
        stand_in: &StandIn,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        let by = self.tcx.type_of(stand_in.by).instantiate_identity();
        let data = self.look(by, added)?;
        let Data::Named(_) = data else { return Err(NotData::of(ty, UNSUPPORTED)) };
        let is_made = self.is_made_from(ty, by);
        let foreign = Foreign::StandIn { source: self.source(ty), by: self.source(by), is_made };
        self.add_foreign(ty, foreign, added);
        Ok(data)
    }

    /// Whether there is an `impl From<by> for ty`.
    pub fn is_made_from(&self, ty: Ty<'tcx>, by: Ty<'tcx>) -> bool {
        let from = self.tcx.get_diagnostic_item(sym::From).expect("a trait of the standard library");
        let (infcx, env) = self.tcx.infer_ctxt().build_with_typing_env(TypingEnv::fully_monomorphized());
        infcx.type_implements_trait(from, [ty, by], env).must_apply_modulo_regions()
    }

    /// A part of `ty` that Rust cannot make of what Blood gives, and why: a type that crosses as another one, or a map with a hasher
    /// of its own. A result can have it, and nothing that Blood gives.
    pub fn only_given(&self, ty: Ty<'tcx>) -> Option<String> {
        let tcx = self.tcx;
        let is_one_way =
            |s: &&StandIn| !self.is_made_from(s.theirs(tcx), tcx.type_of(s.by).instantiate_identity());
        let all: Vec<Ty<'tcx>> = self.stand_ins.iter().filter(is_one_way).map(|s| s.theirs(tcx)).collect();
        let (mut seen, mut open) = (HashSet::new(), vec![ty]);
        while let Some(one) = open.pop() {
            let mut parts = one.walk();
            while let Some(part) = parts.next() {
                let Some(part) = part.as_type().filter(|part| seen.insert(*part)) else { continue };
                let ty::Adt(adt, args) = *part.kind() else { continue };
                if all.contains(&self.erased(part)) {
                    let why = format!(
                        "crosses to Blood only, as Rust cannot make a `{part}` from what stands for it: that needs an \
                         `impl From<..> for {part}`"
                    );
                    return Some(why);
                }
                // An object stays in Rust with all it has. What is no data has no part that crosses.
                if self.objects.contains_key(&self.erased(part)) {
                    parts.skip_current_subtree();
                } else if self.has_hasher_of_its_own(part) {
                    return Some(if part == ty { no_hasher().into() } else { format!("holds a `{part}`, which {}", no_hasher()) });
                } else if self.data.borrow().names.contains_key(&part) && self.stand_in(part).is_none() {
                    open.extend(adt.all_fields().map(|field| field.ty(self.tcx, args)));
                }
            }
        }
        None
    }

    /// Reports the types for which `as` names a type that they cannot be converted into.
    pub fn check_stand_ins(&self) {
        if self.stand_ins.is_empty() {
            return;
        }
        let tcx = self.tcx;
        let from = tcx.get_diagnostic_item(sym::From).expect("a trait of the standard library");
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::fully_monomorphized());
        let implements =
            |to, of| infcx.type_implements_trait(from, [to, of], env).must_apply_modulo_regions();
        for StandIn { item, by, span } in self.stand_ins {
            let (name, other) = (tcx.item_name(*item), tcx.item_name(*by));
            if !tcx.generics_of(*item).is_empty() || !tcx.generics_of(*by).is_empty() {
                self.error(*span, name.as_str(), "cannot cross as another type: one of the two is generic");
                continue;
            }
            let (ty, by) = (tcx.type_of(*item), tcx.type_of(*by));
            let (ty, by) = (ty.instantiate_identity(), by.instantiate_identity());
            let by_ref = Ty::new_imm_ref(tcx, tcx.lifetimes.re_erased, ty);
            if !implements(by, by_ref) {
                let message = format!(
                    "cannot cross as `{other}`: that needs `impl From<&{name}> for {other}`, and \
                     `impl From<{other}> for {name}` if Blood gives one to Rust"
                );
                self.error(*span, name.as_str(), &message);
            } else if self.plain(by).is_none()
                && let Err(NotData { ty: part, why, .. }) = self.data_type(by)
            {
                let message = format!("cannot cross as `{other}`, which is no data: `{part}` {why}");
                self.error(*span, name.as_str(), &message);
            }
        }
    }

    /// The implementations that the wrappers need for types of other crates.
    pub fn foreign(&self) -> Vec<Foreign> {
        let mut all: Vec<_> = self.data.borrow().foreign.values().cloned().collect();
        all.sort_by(|a, b| a.source().cmp(b.source()));
        all
    }

    pub fn add_foreign(&self, ty: Ty<'tcx>, foreign: Foreign, added: &mut Added<'tcx>) {
        if self.data.borrow_mut().foreign.insert(ty, foreign).is_none() {
            added.foreign.push(ty);
        }
    }
}
