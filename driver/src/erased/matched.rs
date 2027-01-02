//! Whether a type is one of the marked ones, with other type parameters.

use super::stand::stands_for;
use crate::marks::ExposedType;
use rustc_middle::ty::{self, ExistentialPredicate as Says, GenericArgsRef, Ty, TyCtxt};

/// If `ty` is the type `t` with other parameters: which of them stands for each of `t`'s own. Without lifetimes.
pub fn matched<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType, ty: Ty<'tcx>) -> Option<Vec<usize>> {
    matched_if(tcx, t, ty, &|is_copy, other| is_copy == other)
}

/// Whether `ty` is the type `t` but for a bound `T: Copy`, which one of the two has.
pub fn differs_in_copy<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType, ty: Ty<'tcx>) -> bool {
    matched_if(tcx, t, ty, &|_, _| true).is_some() && matched(tcx, t, ty).is_none()
}

/// A container of values that are `Copy` is another type than one of any values, so `same` says whether two are one.
fn matched_if<'tcx>(
    tcx: TyCtxt<'tcx>,
    t: &ExposedType,
    ty: Ty<'tcx>,
    same: &dyn Fn(bool, bool) -> bool,
) -> Option<Vec<usize>> {
    // Nearly every type is another one, and to fill in the parameters takes much longer than to see that.
    if let ty::Adt(own, _) = tcx.type_of(t.named()).skip_binder().kind()
        && !matches!(ty.kind(), ty::Adt(other, _) if own == other)
    {
        return None;
    }
    let pattern = tcx.erase_and_anonymize_regions(t.ty(tcx));
    if t.elements.is_empty() {
        return (pattern == ty).then(Vec::new);
    }
    let mut found = vec![None; t.elements.len()];
    if !fits(tcx, pattern, ty, &mut found, same) {
        return None;
    }
    found.into_iter().collect()
}

fn all_fit<'tcx>(
    of_a: GenericArgsRef<'tcx>,
    of_b: GenericArgsRef<'tcx>,
    both: &mut dyn FnMut(Ty<'tcx>, Ty<'tcx>) -> bool,
) -> bool {
    of_a.len() == of_b.len()
        && of_a.iter().zip(of_b.iter()).all(|(a, b)| match (a.as_type(), b.as_type()) {
            (Some(a), Some(b)) => both(a, b),
            _ => a == b,
        })
}

fn fits<'tcx>(
    tcx: TyCtxt<'tcx>,
    pattern: Ty<'tcx>,
    ty: Ty<'tcx>,
    found: &mut [Option<usize>],
    same: &dyn Fn(bool, bool) -> bool,
) -> bool {
    if let Some((own, is_copy)) = stands_for(tcx, pattern) {
        let Some((p, _)) = stands_for(tcx, ty).filter(|(_, other)| same(is_copy, *other)) else {
            return false;
        };
        return *found[own].get_or_insert(p) == p;
    }
    let mut both = |a: Ty<'tcx>, b: Ty<'tcx>| fits(tcx, a, b, found, same);
    match (pattern.kind(), ty.kind()) {
        (ty::Adt(a, of_a), ty::Adt(b, of_b)) if a == b => all_fit(of_a, of_b, &mut both),
        // Each in the order that rustc gives them, which is one of the traits.
        (ty::Dynamic(a, _), ty::Dynamic(b, _)) => {
            a.len() == b.len()
                && a.iter().zip(b.iter()).all(|(a, b)| {
                    a.bound_vars() == b.bound_vars()
                        && match (a.skip_binder(), b.skip_binder()) {
                            (Says::Trait(a), Says::Trait(b)) => {
                                a.def_id == b.def_id && all_fit(a.args, b.args, &mut both)
                            }
                            (Says::Projection(a), Says::Projection(b)) => {
                                let terms = (a.term.as_type(), b.term.as_type());
                                a.def_id == b.def_id
                                    && all_fit(a.args, b.args, &mut both)
                                    && matches!(terms, (Some(a), Some(b)) if both(a, b))
                            }
                            (a, b) => a == b,
                        }
                })
        }
        (ty::Ref(_, a, m), ty::Ref(_, b, n)) => m == n && both(*a, *b),
        (ty::Slice(a), ty::Slice(b)) => both(*a, *b),
        (ty::Array(a, m), ty::Array(b, n)) => m == n && both(*a, *b),
        (ty::Tuple(a), ty::Tuple(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| both(a, b)),
        _ => pattern == ty,
    }
}
