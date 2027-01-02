//! Tuples of two to four parts. As a parameter all parts are data or values of Blood; as a result they can be objects and
//! borrows, too, but no `&mut` of an object, and no data of any size next to a borrow.

use crate::kinds::data::{Added, Data, NotData};
use crate::reasons;
use crate::subset::{Collector, PlainKind, Refusal, Shape, plain_parts};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{List, Ty};

/// How many parts a tuple may have: as many as Blood's standard library can compare.
pub const TUPLES: std::ops::RangeInclusive<usize> = 2..=4;

type Parts<'tcx> = &'tcx List<Ty<'tcx>>;

pub fn tuple(parts: Vec<Shape>) -> Shape {
    plain_parts(PlainKind::Tuple, parts)
}

/// One of plain data.
pub fn data<'tcx>(c: &Collector<'_, 'tcx>, parts: Parts<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
    parts.iter().map(|part| c.data(part, unexposed)).collect::<Option<_>>().map(tuple)
}

/// One inside of data of any size.
pub fn look<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    parts: Parts<'tcx>,
    added: &mut Added<'tcx>,
) -> Result<Data, NotData<'tcx>> {
    match parts.len() {
        0 => Ok(Data::Unit),
        1 => Err(NotData::of(ty, "has one part, and Blood has no such tuple")),
        // What `Eq` and the like have in Blood's standard library.
        5.. => Err(NotData::of(ty, "has more than four parts, too many for Blood")),
        _ => Ok(Data::Tuple(parts.iter().map(|part| c.look(part, added)).collect::<Result<_, _>>()?)),
    }
}

/// One of anything that crosses.
pub fn shape<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    parts: Parts<'tcx>,
) -> Result<Shape, Refusal<'tcx>> {
    let shape = |part| c.shape(part).map_err(|why| why.in_whole(ty));
    Ok(tuple(parts.iter().map(shape).collect::<Result<_, _>>()?))
}

pub fn result<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    parts: Parts<'tcx>,
    shape: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    // Plain data is fine as it is.
    if c.plain(ty).is_some() {
        return Ok(shape.clone());
    }
    let part = |of: Ty<'tcx>| {
        let shape = c.result(of)?;
        let why = if shape.lent_mut().is_some() {
            reasons::advised("is `&mut`, which crosses alone or in an `Option`: return it without the tuple")
        } else if let Shape::Nested(_) = shape.optional().unwrap_or(&shape) {
            reasons::advised("is data of any size next to a borrow: return the two from functions of their own")
        } else {
            return Ok(shape);
        };
        Err(Refusal::of(ty, format!("holds a `{of}`, which {why}")))
    };
    Ok(tuple(parts.iter().map(part).collect::<Result<_, _>>()?))
}
