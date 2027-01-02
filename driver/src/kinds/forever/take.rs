//! Which parameters Rust may keep for ever: a text and a slice of numbers, also in an `Option`.

use crate::subset::Shape;
use rustc_middle::ty::{self, Ty};

/// Whether the parameter of the type `ty` is one. It goes by the `'static` in the type itself: a lifetime that only a bound
/// makes `'static` can stand elsewhere in the signature as well, where no copy is made.
pub fn is_one(ty: Ty<'_>, shape: &Shape) -> bool {
    let ty = match ty.kind() {
        // The shape says that it is an `Option`.
        ty::Adt(_, args) if shape.optional().is_some() => args.type_at(0),
        _ => ty,
    };
    let is_copied = match shape.optional().unwrap_or(shape) {
        Shape::Str => true,
        // The copies are compared byte by byte, and a struct can have bytes that say nothing.
        Shape::Slice { mutable: false, element, .. } => matches!(**element, Shape::Scalar(_)),
        _ => false,
    };
    is_copied && matches!(ty.kind(), ty::Ref(lifetime, ..) if lifetime.is_static())
}
