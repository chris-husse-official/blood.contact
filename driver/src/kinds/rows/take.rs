//! A `Vec` of what has a value of a type parameter in it: as a parameter by value, and as a result.

use crate::erased;
use crate::kinds::data::{Passed, take as data_take};
use crate::subset::{Collector, Refusal, Shape, is_given};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::Ty;

/// A `Vec` with the element `row`.
pub fn data<'tcx>(c: &Collector<'_, 'tcx>, row: Ty<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
    // A type of the crate may have a list of itself, and one with a type parameter is no data.
    let parts = || row.walk().filter_map(|part| part.as_type());
    let is_known = |ty| c.exposed_with(ty).is_some_and(|(_, of)| !of.is_empty());
    if !parts().any(|ty| erased::parameter(c.tcx, ty).is_some()) || parts().any(is_known) {
        return None;
    }
    Some(Shape::Rows(Box::new(c.data(row, unexposed)?)))
}

pub fn parameter<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    // Next to a value of Blood's, its own text or list crosses as a copy of it.
    if !shape.owns_buffer() || is_given(shape) {
        return Ok(shape.clone());
    }
    data_take::parameter(c, ty, ty, Passed::ByValue)
}

/// Why none is taken behind a `&` or a `&mut`.
pub const LENT: &str = "is a list of copies, which Blood gives away: take it by value";

/// Why none is given behind a `&`; the same holds for other plain data with such a value in it.
pub const STAYS_IN_RUST: &str = "holds a value of Blood that stays in Rust: return a `&` of that value itself";
