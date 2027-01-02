//! Tuples of up to twelve parts, where one of a single part is that part for Blood. As a parameter all parts are data or values of Blood; as a result they can be whatever a result
//! can be, each in the way in which it crosses alone: data of any size next to a borrow has a stream of its own.

use crate::kinds::data::{Added, Data, NotData};
use crate::subset::{Collector, PlainKind, Refusal, Shape, plain_parts};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{List, Ty};

/// How many parts a tuple may have that is not `()`: as many as Blood's standard library can compare.
pub const TUPLES: std::ops::RangeInclusive<usize> = 1..=12;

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
        // What `Eq` and the like have in Blood's standard library.
        13.. => Err(NotData::of(ty, "has more than twelve parts, too many for Blood")),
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
    Ok(tuple(parts.iter().map(|of| c.result(of)).collect::<Result<_, _>>()?))
}
