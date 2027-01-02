//! What the result of a function borrows from, and whether its bounds ask anything of lifetimes that Blood cannot promise.
//! The rules are in [`crate::borrows`]: here is what they look at.

use super::function::Asked;
use super::gives::Gives;
use super::{Collector, Shape};
use crate::borrows::{self, Borrows, Outlives};
use crate::generic;
use crate::kinds::element;
use crate::kinds::closure::bounds::Bounds;
use crate::kinds::object::lends::Lenders;
use crate::reasons;
use rustc_middle::ty::{self, FnSig, Region, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    /// For a type that a `pub type` names: that type, and how many lifetimes the `pub type` has.
    pub fn alias(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, usize)> {
        let exposed = self.exposed_as(ty)?;
        let count = |alias| self.tcx.generics_of(alias).count() - exposed.elements.len();
        exposed.alias.map(|alias| (exposed.ty(self.tcx), count(alias)))
    }

    /// What the bounds say about lifetimes. Refused if one ties lifetimes to each other in a way that the signature does not
    /// show.
    pub fn said_by_bounds(
        &self,
        asked: &Asked<'_, 'tcx>,
        closures: &Bounds<'tcx>,
    ) -> Result<Vec<Outlives<'tcx>>, String> {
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
        // `Map: Deserialize<'de>` ties nothing to `'de` if `Map` has no lifetimes and the trait for all of them.
        let is_for_all = |bound: &ty::Clause<'tcx>| match bound.kind().no_bound_vars() {
            Some(ty::ClauseKind::Trait(of)) => {
                borrows::lifetimes(tcx, of.self_ty()).is_empty()
                    && generic::holds(tcx, ty::TypingEnv::fully_monomorphized(), of.trait_ref)
            }
            _ => false,
        };
        let bounds = closures.without(bounds).into_iter();
        let bounds = bounds.filter(|bound| !self.is_of_value(*bound) && !is_for_all(bound));
        // `Self::Item` is `&'a K`, and a bound on that may hold for every `'a`.
        let bounds = bounds.map(|bound| generic::normalized(tcx, item, bound)).collect();
        borrows::said_by_bounds(tcx, bounds).map_err(without_advice)
    }

    /// The `'a` of `fn f<'a>(g: impl Fn(u8) -> bool + 'a) -> Held<'a>`: it stands in a bound on a closure that Rust keeps, and in
    /// no other bound and nothing that a closure gets or gives.
    fn only_of_closures(&self, asked: &Asked<'_, 'tcx>, closures: &Bounds<'tcx>) -> Vec<Region<'tcx>> {
        let (tcx, item) = (self.tcx, asked.item);
        let all: Vec<_> = tcx.predicates_of(item).instantiate(tcx, asked.args).predicates;
        let of_closure = |bound: &ty::Clause<'tcx>| match bound.kind().skip_binder() {
            ty::ClauseKind::TypeOutlives(of) if closures.of(of.0).is_some_and(|closure| closure.kept.is_some()) => Some(of.1),
            _ => None,
        };
        let has = |lifetime| {
            let mut found = false;
            let others = all.iter().filter(|bound| of_closure(bound).is_none());
            others.for_each(|bound| tcx.for_each_free_region(bound, |of| found |= of == lifetime));
            closures.types().for_each(|ty| tcx.for_each_free_region(&ty, |of| found |= of == lifetime));
            found
        };
        all.iter().filter_map(of_closure).filter(|lifetime| !has(*lifetime)).collect()
    }

    /// What each lifetime in the result and the error comes from, and what an argument may hold after the call, for a `signature` without
    /// closures. `said` is from [`Self::said_by_bounds`]. What is lent of an object that Rust may copy is a copy in `gives` from then on.
    pub fn borrowed(
        &self,
        asked: &Asked<'_, 'tcx>,
        signature: FnSig<'tcx>,
        parameters: &[(String, Shape)],
        gives: &mut Gives<'tcx>,
        said: Vec<Outlives<'tcx>>,
        closures: &Bounds<'tcx>,
    ) -> Result<Borrows, String> {
        let known = borrows::Known::in_body(self.tcx, asked.item, asked.args, signature, gives.output, said);
        let known = known.with_closures_for(self.only_of_closures(asked, closures));
        let lenders = Lenders::new(&known, signature.inputs(), parameters);
        gives.is_of_copy = lenders.lend(self, gives.output);
        gives.each_output(|ty, shape| lenders.copy(self, ty, shape));
        let borrows = borrows::sources(&known, signature, &gives.outputs(), parameters, &|ty| self.alias(ty)).map_err(without_advice)?;
        // A future that Blood starts goes on behind the call, where nobody compares addresses any more.
        if gives.is_future
            && let Some((name, _)) = parameters.iter().enumerate().find(|(i, _)| element::back::is_told(&borrows.result, parameters, *i)).map(|(_, p)| p)
        {
            return Err(format!(
                "its future gives a borrow of `{name}`, a value of Blood that Rust only has until then: return which one it is"
            ));
        }
        Ok(borrows)
    }
}

fn without_advice(why: String) -> String {
    reasons::advised(&why).to_string()
}
