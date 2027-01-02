//! A `Vec` of what has a value of a type parameter in it: as a parameter by value, and as a result.

use super::{Collection, Rows};
use crate::erased::{self, Needs};
use crate::kinds::data::{Passed, take as data_take};
use crate::kinds::tuple::take::tuple;
use crate::subset::{Collector, Refusal, Shape};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty, TyCtxt, Upcast};
use rustc_span::sym;

/// A collection of `row`: of one that Rust can make itself, if it is of the standard library.
pub fn data<'tcx>(
    c: &Collector<'_, 'tcx>,
    source: Collection,
    row: Ty<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    if !has_values(c, row) && !c.is_beside.get() { None } else { Some(rows(source, c.data(row, unexposed)?)) }
}

/// Whether it has a value of a type parameter in it, and no type of the crate that is generic. Such a type may hold itself.
pub fn has_values<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>) -> bool {
    let parts = || ty.walk().filter_map(|part| part.as_type());
    // One with a name for values of other bounds is an object, too, and the reason why it does not cross says so.
    let is_named = |ty| {
        c.container(ty).is_some() || c.types.iter().any(|t| erased::differs_in_copy(c.tcx, t, c.erased(ty)))
    };
    parts().any(|ty| erased::parameter(c.tcx, ty).is_some()) && !parts().any(is_named)
}

fn rows(source: Collection, of: Shape) -> Shape {
    Shape::Rows(Box::new(Rows { of, source }))
}

/// A `VecDeque`, a set or a map. Blood gets a list of the values, or of the pairs: what it has under these names holds only what
/// may be dropped anywhere, and compares and hashes in its own way.
pub fn collection<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
    let ty::Adt(_, args) = ty.kind() else { return None };
    let source = of_std(c.tcx, ty)?;
    // Without a value in it, a list is the same for Blood as one in a stream, and nothing else here is.
    let is_list = source == Collection::VecDeque && c.is_beside.get();
    if !has_values(c, ty) && !is_list || c.exposed_with(ty).is_some() {
        return None;
    }
    let (count, hasher) = match source {
        Collection::HashMap => (2, Some(args.type_at(2))),
        Collection::BTreeMap => (2, None),
        Collection::HashSet => (1, Some(args.type_at(1))),
        _ => (1, None),
    };
    // What follows is an allocator. A hash map has none in its type that is stable.
    let allocator = args.types().nth(count).filter(|_| hasher.is_none());
    if allocator.is_some_and(|of| !c.has_global_allocator(of)) {
        return None;
    }
    let mut parts = (0..count).map(|i| c.data(args.type_at(i), unexposed)).collect::<Option<Vec<_>>>()?;
    Some(rows(source, if count == 1 { parts.remove(0) } else { tuple(parts) }))
}

fn of_std(tcx: TyCtxt<'_>, ty: Ty<'_>) -> Option<Collection> {
    let adt = ty.ty_adt_def()?;
    let all = [
        (sym::VecDeque, Collection::VecDeque),
        (sym::HashSet, Collection::HashSet),
        (sym::BTreeSet, Collection::BTreeSet),
        (sym::HashMap, Collection::HashMap),
        (sym::BTreeMap, Collection::BTreeMap),
    ];
    all.into_iter().find(|(name, _)| tcx.is_diagnostic_item(*name, adt.did())).map(|(_, source)| source)
}

/// What Rust needs of the values in the sets and maps in `types`, to make them of what Blood gives.
pub fn needs<'tcx>(tcx: TyCtxt<'tcx>, types: impl Iterator<Item = Ty<'tcx>>) -> Needs {
    let mut bounds: Vec<ty::Clause<'tcx>> = Vec::new();
    for ty in types.flat_map(|ty| ty.walk()).filter_map(|part| part.as_type()) {
        let (Some(source), ty::Adt(_, args)) = (of_std(tcx, ty), ty.kind()) else { continue };
        let traits: &[_] = match source {
            Collection::HashSet | Collection::HashMap => &[sym::Eq, sym::Hash],
            Collection::BTreeSet | Collection::BTreeMap => &[sym::Ord],
            Collection::Vec | Collection::Slice | Collection::VecDeque => &[],
        };
        let traits = traits.iter().filter_map(|name| tcx.get_diagnostic_item(*name));
        bounds.extend(traits.map(|of| -> ty::Clause<'tcx> { ty::TraitRef::new(tcx, of, [args.type_at(0)]).upcast(tcx) }));
    }
    // Any other key is refused as what it is.
    erased::needs(tcx, &bounds).unwrap_or_default()
}

pub fn parameter<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    // Next to a value of Blood's, its own text or list crosses as a copy of it.
    if !shape.owns_buffer() || shape.is_given() {
        return Ok(shape.clone());
    }
    data_take::parameter(c, ty, ty, Passed::ByValue)
}

/// Why none is taken behind a `&` or a `&mut`.
pub const LENT: &str = "is a list of copies, which Blood gives away: take it by value";

/// Why none is given behind a `&`; the same holds for other plain data with such a value in it.
pub const STAYS_IN_RUST: &str =
    "holds a value of Blood that stays in Rust: return a `&` of that value itself";
