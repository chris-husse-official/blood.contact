//! What the result of a function borrows from, and whether its bounds ask anything of lifetimes that Blood cannot promise.
//! The rules are in [`crate::borrows`]: here is what they look at.

use super::function::Asked;
use super::gives::Gives;
use super::{Collector, Shape, fills};
use crate::borrows::{self, Source};
use crate::kinds::closure::bounds::Bounds;
use crate::reasons;
use rustc_middle::ty::{self, FnSig, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    /// For a type that a `pub type` names: that type, and how many lifetimes the `pub type` has.
    pub fn alias(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, usize)> {
        let exposed = self.exposed_as(ty)?;
        let count = |alias| self.tcx.generics_of(alias).count() - exposed.elements.len();
        exposed.alias.map(|alias| (exposed.ty(self.tcx), count(alias)))
    }

    /// Refuses bounds that would tie lifetimes to each other in a way that the signature does not show.
    pub fn check_bounds(&self, asked: &Asked<'_, 'tcx>, closures: &Bounds<'tcx>) -> Result<(), String> {
        let (tcx, item, args) = (self.tcx, asked.item, asked.args);
        let bounds = tcx.predicates_of(item);
        // Those of the `impl` hold for every lifetime then: `generic::arguments` has seen to that, and `check_type` to
        // those of a trait that the mark names.
        let bounds = if asked.takes_apart() {
            Vec::new()
        } else if asked.is_of_alias() || tcx.trait_of_assoc(item).is_some() {
            bounds.instantiate_own(tcx, args).map(|(bound, _)| bound).collect()
        } else {
            bounds.instantiate(tcx, args).predicates
        };
        let is_for_call = |bound: &ty::Clause<'tcx>| {
            let mut all = Vec::new();
            tcx.for_each_free_region(bound, |r| all.push(fills::is_for_call(r)));
            !all.is_empty() && all.into_iter().all(|is| is)
        };
        let bounds = closures.without(bounds).into_iter();
        let bounds = bounds.filter(|bound| !self.is_of_value(*bound) && !is_for_call(bound)).collect();
        borrows::check_bounds(tcx, bounds).map_err(without_advice)
    }

    /// What each lifetime in the result comes from, for a `signature` without closures. [`Self::check_bounds`] has to come
    /// first.
    pub fn borrowed(
        &self,
        asked: &Asked<'_, 'tcx>,
        signature: FnSig<'tcx>,
        parameters: &[(String, Shape)],
        gives: &Gives<'tcx>,
    ) -> Result<Vec<Vec<Source>>, String> {
        let known = borrows::Known::in_body(self.tcx, asked.item, asked.args, signature, gives.output);
        let sources =
            borrows::sources(&known, signature, gives.ok, &gives.result, parameters, &|ty| self.alias(ty));
        sources.map_err(without_advice)
    }
}

fn without_advice(why: String) -> String {
    reasons::advised(&why).to_string()
}
