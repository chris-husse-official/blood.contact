//! A lookup by what is only like a key: `map.get(&Pair { .. })` where the keys are tuples. Rust has `Q: Equivalent<K>` or `K: Borrow<Q>`
//! for that, and the mark `with = [get(Q = like)]` asks for it. Blood says with `std.Equivalent<K>` what is like a `K`.

use super::{Collector, Refusal, Shape};
use crate::erased;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClauseKind, GenericArgsRef, Ty, TyCtxt};
use std::collections::BTreeSet;

const ALONE: &str = "has what is only like a key in it, which crosses alone as a `&Q`";
const SEVERAL: &str = "is like a key, as is another argument, and nothing of Blood's compares the two";
const WITHOUT_KEY: &str = "is like a key, and the bounds name no type of the keys, or more than one";

/// Whether a value that is like a key is the type or a part of it.
pub fn is_in<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    ty.walk().filter_map(|part| part.as_type()).any(|ty| erased::is_asked(tcx, ty))
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The parameter `ty` of `item`, if something like a key is in it.
    pub(super) fn like_parameter(
        &self,
        item: DefId,
        args: GenericArgsRef<'tcx>,
        ty: Ty<'tcx>,
    ) -> Option<Result<Shape, Refusal<'tcx>>> {
        let tcx = self.tcx;
        if !is_in(tcx, ty) {
            return None;
        }
        let inputs = tcx.fn_sig(item).instantiate(tcx, args).skip_binder().inputs();
        if inputs.iter().filter(|ty| is_in(tcx, **ty)).count() > 1 {
            return Some(Err(Refusal::of(ty, SEVERAL)));
        }
        let shape = match *ty.kind() {
            ty::Ref(_, to, ty::Mutability::Not) if erased::is_asked(tcx, to) => match self.key_of(item, args) {
                Some((number, name)) => Ok(Shape::Ref {
                    mutable: false,
                    to: Box::new(Shape::Element { number, name, like: true }),
                }),
                None => Err(Refusal::of(ty, WITHOUT_KEY)),
            },
            _ => Err(Refusal::of(ty, ALONE)),
        };
        Some(shape)
    }

    /// The type parameter of Blood's that the bounds of `item` name together with what is like it. None if they name several: a
    /// value of one would be compared as if it were of the other.
    fn key_of(&self, item: DefId, args: GenericArgsRef<'tcx>) -> Option<(usize, String)> {
        let tcx = self.tcx;
        let bounds = tcx.predicates_of(item).instantiate(tcx, args).predicates;
        let mut keys = BTreeSet::new();
        for bound in bounds {
            let args = match bound.kind().skip_binder() {
                ClauseKind::Trait(of) => of.trait_ref.args,
                ClauseKind::Projection(of) => of.projection_term.args,
                _ => continue,
            };
            let parts: Vec<Ty<'tcx>> = args.types().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type()).collect();
            if parts.iter().any(|ty| erased::is_asked(tcx, *ty)) {
                keys.extend(parts.iter().filter_map(|ty| erased::parameter(tcx, *ty)));
            }
        }
        let number = keys.pop_first().filter(|_| keys.is_empty())?;
        Some((number, self.scope.get(number)?.to_string()))
    }
}
