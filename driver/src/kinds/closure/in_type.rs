//! Closures that are in the type of what a function gives: `extract_if<F>(f: F) -> ExtractIf<F>`. A closure of Blood's has no name,
//! so nothing could be exposed that has it in its type. A box for any closure has one, and where a `pub type` has the result with
//! such a box, as `pub type Extract<'a> = ExtractIf<'a, Box<dyn FnMut(&u64) -> bool + 'a>>`, the closure goes into that. For an
//! iterator without one, as the `Map<I, F>` of `map(f)`, the driver writes it: see [`crate::given`].

use super::bounds::{Bound, is_one};
use super::by_trait::Found;
use super::{Annotated, Closure, Kind};
use crate::kinds::object::boxed::{boxed_as, plain};
use crate::subset::function::Asked;
use crate::subset::{Choice, Collector};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, BottomUpFolder, GenericArg, GenericArgs, GenericArgsRef, Ty, TypeFoldable};

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether `item` takes a closure by a parameter of its own, so that a box which is there now is one of these.
    fn takes_by_parameter(&self, item: DefId) -> bool {
        let inputs = self.tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
        inputs.iter().any(|ty| matches!(ty.kind(), ty::Param(p) if is_one(self.tcx, item, p.index)))
    }

    /// Whether a box that `item` takes now is one of these: none is written there. Then the body knows nothing of its type.
    pub(super) fn has_only_boxes_of_parameters(&self, item: DefId) -> bool {
        let inputs = self.tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
        let has_own = |ty: &Ty<'tcx>| ty.walk().filter_map(|part| part.as_type()).any(|part| self.held(part).is_some());
        self.takes_by_parameter(item) && !inputs.iter().any(has_own)
    }

    /// The types of a closure in such a box. The compiler has to be told: it sees only a parameter there, of any type.
    pub(super) fn annotated_in_box(&self, item: DefId, closure: &Closure, bound: &Bound<'tcx>) -> Option<Annotated> {
        let is_boxed = closure.passed.0.contains("Box::new(") && self.takes_by_parameter(item);
        let ty::Tuple(parameters) = bound.parameters.kind() else { return None };
        let kept = closure.kept.filter(|_| is_boxed)?;
        let annotated = self.annotated(parameters, bound.result, bound.waits);
        let name = match closure.kind {
            Kind::Fn => "Fn",
            Kind::FnMut => "FnMut",
            Kind::FnOnce => "FnOnce",
        };
        let more = [(kept.send, " + Send"), (kept.sync, " + Sync")];
        let more: String = more.into_iter().filter_map(|(is, more)| is.then_some(more)).collect();
        let held = format!("dyn {name}({}) -> {}{more}", annotated.parameters.join(", "), annotated.result);
        Some(Annotated { held: Some(held), ..annotated })
    }

    /// The type `ty`, which `asked` gives, with a box for each closure parameter of the function in it. `None`: there is none in it.
    pub fn with_boxed_closures(&self, asked: &Asked<'_, 'tcx>, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let (tcx, item) = (self.tcx, asked.item);
        let bounds = tcx.predicates_of(item).instantiate(tcx, asked.args).predicates;
        let boxed = |closure: Ty<'tcx>| {
            let ty::Param(p) = closure.kind() else { return None };
            if !is_one(tcx, item, p.index) {
                return None;
            }
            let own = bounds.iter().filter(|bound| match bound.kind().skip_binder() {
                ty::ClauseKind::Trait(bound) => bound.self_ty() == closure,
                ty::ClauseKind::Projection(bound) => bound.projection_term.self_ty() == closure,
                _ => false,
            });
            let own: Vec<_> = own.map(|bound| plain(tcx, item, *bound)).collect();
            // Blood gives one that borrows nothing.
            self.says_of(item, closure, &own).first().map(|says| boxed_as(tcx, says, tcx.lifetimes.re_static))
        };
        let ty_op = |ty| boxed(ty).unwrap_or(ty);
        let new = ty.fold_with(&mut BottomUpFolder { tcx, ty_op, lt_op: |lifetime| lifetime, ct_op: |value| value });
        (new != ty).then_some(new)
    }

    /// The box for each closure parameter of `item` that is in its result, by the number of the parameter.
    pub fn closures_in_type(&self, item: DefId, args: GenericArgsRef<'tcx>) -> Choice<'tcx> {
        let tcx = self.tcx;
        let own = tcx.generics_of(item).own_params.iter();
        let closures: Vec<u32> = own.map(|p| p.index).filter(|index| is_one(tcx, item, *index)).collect();
        if closures.is_empty() {
            return Vec::new();
        }
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args));
        let is_one_of = |ty: Ty<'tcx>| matches!(ty.kind(), ty::Param(p) if closures.contains(&p.index));
        let parts = signature.output().walk().filter_map(|part| part.as_type());
        let mut holders = parts.filter(|ty| {
            ty.ty_adt_def().is_some() && ty.walk().any(|part| part.as_type().is_some_and(is_one_of))
        });
        holders.find_map(|holder| self.types.iter().find_map(|t| self.boxes(t.alias?, holder, &is_one_of))).unwrap_or_default()
    }

    /// What `alias` has in the places where `ty` has closures, if it is the same type otherwise.
    fn boxes(&self, alias: DefId, ty: Ty<'tcx>, is_closure: &dyn Fn(Ty<'tcx>) -> bool) -> Option<Choice<'tcx>> {
        let tcx = self.tcx;
        let (mut found, mut boxes) = (Found::default(), Vec::new());
        let pattern = tcx.type_of(alias).instantiate_identity();
        let fits = found.fits_but(pattern.into(), ty.into(), &mut |there, here| {
            let is_box = is_closure(here) && self.held(there).is_some();
            if let (true, ty::Param(p)) = (is_box, here.kind()) {
                boxes.push((p.index, there));
            }
            is_box
        });
        if !fits || boxes.is_empty() {
            return None;
        }
        let args = GenericArgs::for_item(tcx, alias, |p, _| match found.of.get(&p.index) {
            Some(is) => *is,
            None if matches!(p.kind, ty::GenericParamDefKind::Lifetime) => tcx.lifetimes.re_static.into(),
            None => tcx.mk_param_from_def(p),
        });
        let boxed = |of: Ty<'tcx>| GenericArg::from(ty::EarlyBinder::bind(of).instantiate(tcx, args));
        Some(boxes.into_iter().map(|(index, of)| (index, boxed(of))).collect())
    }
}
