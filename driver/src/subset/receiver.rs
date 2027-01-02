//! The signature that the wrapper calls, with its `self`: that of a method of a trait, and that of a method of what an
//! exposed pointer leads to.

use super::Collector;
use super::function::Asked;
use crate::erased;
use crate::generic;
use crate::marks::{ExposedType, Pointer};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    /// `signature` as the wrapper calls it, and what it puts in front of `self` to get to what the exposed pointer leads to.
    pub fn receiver(
        &self,
        asked: &Asked<'_, 'tcx>,
        signature: FnSig<'tcx>,
    ) -> Result<(FnSig<'tcx>, &'static str), String> {
        let (tcx, item) = (self.tcx, asked.item);
        let is_generic = tcx.generics_of(item).requires_monomorphization(tcx);
        let is_filled = asked.is_of_alias() || is_generic || tcx.trait_of_assoc(item).is_some();
        let signature = match asked.of_trait() {
            Some(m) => generic::normalized(tcx, item, m.signature(tcx, signature)),
            None if is_filled => generic::normalized(tcx, item, signature),
            None => signature,
        };
        let is_method = tcx.opt_associated_item(item).is_some_and(|item| item.is_method());
        match asked.owner.filter(|owner| owner.pointer.is_some() && is_method) {
            Some(owner) => self.through_pointer(owner, item, signature),
            None => match (asked.owner, asked.self_is().behind) {
                (Some(owner), levels) if levels > 0 && is_method => self.through_deref(owner, item, signature, levels),
                _ => Ok((signature, "")),
            },
        }
    }

    /// The signature of a method of what the exposed pointer `owner` leads to, as one of the pointer: with that as `self`. And
    /// what the wrapper puts in front of it to get there.
    fn through_pointer(
        &self,
        owner: &ExposedType,
        item: DefId,
        signature: FnSig<'tcx>,
    ) -> Result<(FnSig<'tcx>, &'static str), String> {
        let tcx = self.tcx;
        let named = |of| ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(of));
        let args = erased::arguments(tcx, owner.named(), |_| erased::WORDS, |p| named(p.def_id).into());
        let own = tcx.type_of(owner.named()).instantiate(tcx, args);
        let (first, rest) = signature.inputs().split_first().expect("a method has a `self`");
        let is_same = |a, b| self.erased(a) == self.erased(b);
        let (lifetime, mutability) = match *first.kind() {
            ty::Ref(lifetime, to, mutability) if is_same(to, owner.behind(own)) => (lifetime, mutability),
            // The pointer itself, or a borrow of it.
            _ if is_same(*first, own) || is_same(first.builtin_deref(true).unwrap_or(*first), own) => {
                return Ok((signature, ""));
            }
            _ => return Err(format!("its `self` is `{first}`")),
        };
        let with = |signature: FnSig<'tcx>, first, rest: &[Ty<'tcx>]| {
            let types: Vec<_> =
                [first].into_iter().chain(rest.iter().copied()).chain([signature.output()]).collect();
            FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
        };
        match (owner.pointer, *own.kind()) {
            (Some(Pointer::Ref), _) if mutability.is_mut() => Err("it needs a `&mut`".into()),
            // What it borrows stays there as long as what the pointer borrows, which outlives the pointer.
            (_, ty::Ref(outer, _, ty::Mutability::Not)) => {
                let signature =
                    ty::fold_regions(tcx, signature, |r, _| if r == lifetime { outer } else { r });
                let for_call = ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(u32::MAX));
                Ok((with(signature, Ty::new_imm_ref(tcx, for_call, own), &signature.inputs()[1..]), "&**"))
            }
            _ => {
                let through = if mutability.is_mut() { "&mut **" } else { "&**" };
                Ok((with(signature, Ty::new_ref(tcx, lifetime, own, mutability), rest), through))
            }
        }
    }
}
