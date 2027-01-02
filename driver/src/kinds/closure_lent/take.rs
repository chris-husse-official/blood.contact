//! Where a closure may stand that is lent for the call: behind a reference too, and where no lifetime ties it to anything else.

use crate::borrows;
use crate::reasons;
use crate::subset::Shape;
use rustc_middle::ty::{self, Region, Ty, TyCtxt};

/// What a reference leads to, and how one is made.
pub fn behind_reference(ty: Ty<'_>) -> Option<(Ty<'_>, (&'static str, &'static str))> {
    let ty::Ref(_, of, mutability) = *ty.kind() else { return None };
    Some((of, (if mutability.is_mut() { "&mut " } else { "&" }, "")))
}

/// Refuses a lifetime that links a closure to another parameter or to what the call gives: `of_others` are theirs.
pub fn check_lifetimes<'tcx>(
    tcx: TyCtxt<'tcx>,
    inputs: &[Ty<'tcx>],
    parameters: &[(String, Shape)],
    of_others: &[Region<'tcx>],
) -> Result<(), String> {
    for (ty, (name, shape)) in inputs.iter().zip(parameters) {
        let Shape::Closure(closure) = shape else { continue };
        // The lifetime of one that owns all it has says nothing about another.
        if closure.kept.is_some() && !ty.is_ref() {
            continue;
        }
        let own = borrows::lifetimes(tcx, *ty);
        if closure.kept.is_none() && own.iter().any(|lifetime| lifetime.is_static()) {
            return Err(format!(
                "the closure `{name}` is lent for `'static`, and Blood lends one for the call only"
            ));
        }
        if let Some(lifetime) = own.iter().find(|lifetime| of_others.contains(lifetime)) {
            let why = format!(
                "the lifetime `{lifetime}` of the closure `{name}` stands in another type, too, and Blood lends a \
                 closure for the call only: leave it out"
            );
            return Err(reasons::advised(&why).into());
        }
    }
    Ok(())
}
