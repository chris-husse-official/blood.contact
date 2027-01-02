//! Where a `&mut` may stand. As a parameter: of an object, of a text or a list of numbers, of a list of values of Blood.
//! As a result: of an object that is not `Copy`, and of a value of Blood. Data gets a struct first: see `lent.rs`. `&mut` slices
//! are for `slice`.

use crate::reasons;
use crate::subset::{Refusal, Shape};
use rustc_middle::ty::Ty;

/// The result `&mut` of `to`.
pub fn result<'tcx>(ty: Ty<'tcx>, to: &Shape, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    match to {
        // Blood gets a type of its own for a borrowed object: `T.Ref`, or `T.Mut`.
        Shape::Object(object) if object.drop_symbol.is_some() => Ok(shape.clone()),
        // And one for a value of its own that it may change: `Place<T>`.
        Shape::Element { .. } => Ok(shape.clone()),
        Shape::Object(_)
        | Shape::Scalar(_)
        | Shape::Str
        | Shape::Slice { .. }
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Plain(_)
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Values { .. }
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => Err(Refusal::of(
            ty,
            reasons::advised(
            "is `&mut`, and of what Rust lends, Blood can change objects, data without objects and borrows in it, and \
             the elements of a slice: offer a function that changes it",
            ),
        )),
    }
}
