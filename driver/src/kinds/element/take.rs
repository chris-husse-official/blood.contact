//! A value of a type parameter and a list of them. Both may be parameters and results, alone, in an `Option` and in a tuple. A
//! parameter can also be a `&` of a value and a `&mut` of a list; a result a `&` of both, and a `&mut` of a value.

use crate::reasons;
use crate::subset::{Collector, Refusal, Shape};
use rustc_middle::ty::Ty;

/// Why no struct and no map of data holds one.
pub const NO_DATA: &str = "is a value of Blood, which crosses alone, in an `Option`, a tuple or an array, and in a `Vec` of those by \
                           value: a struct or a map that holds one does not cross";

/// A value of the parameter with this number.
pub fn data(c: &Collector<'_, '_>, number: usize) -> Option<Shape> {
    Some(Shape::Element { number, name: c.scope.get(number)?.to_string() })
}

/// A `Vec` of such values.
pub fn list(c: &Collector<'_, '_>, number: usize) -> Option<Shape> {
    Some(Shape::Values { number, name: c.scope.get(number)?.to_string() })
}

/// The parameter `&Vec<T>` or `&mut Vec<T>`.
pub fn lent_list_parameter<'tcx>(ty: Ty<'tcx>, mutable: bool, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    if mutable {
        Ok(shape.clone())
    } else {
        Err(Refusal::of(ty, reasons::advised("is a list that Rust only reads: take a `&[T]`")))
    }
}

/// The result `&Vec<T>`: a slice of the values.
pub fn lent_list_result(number: usize, name: &str) -> Shape {
    Shape::Slice { mutable: false, element: Box::new(Shape::Element { number, name: name.into() }) }
}
