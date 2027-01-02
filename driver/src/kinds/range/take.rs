//! Which types are ranges. One of data or of values of Blood may stand where a tuple of such may. A parameter that can be any
//! range is two of `Bound`: see [`crate::kinds::plain`].

use crate::kinds::data::{Added, Data, NotData};
use crate::subset::{Collector, Field, Plain, PlainKind, Shape, Variant};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{AdtDef, GenericArgsRef, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether it is a `Range` or a `RangeInclusive` that the crate has no name for.
    pub fn is_range(&self, ty: Ty<'tcx>, adt: AdtDef<'tcx>) -> bool {
        (self.tcx.is_lang_item(adt.did(), LangItem::Range) || self.is_inclusive(adt))
            && self.exposed_as(ty).is_none()
            && self.stand_in(ty).is_none()
    }

    fn is_inclusive(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_lang_item(adt.did(), LangItem::RangeInclusiveStruct)
    }
}

/// One of plain data.
pub fn data<'tcx>(
    c: &Collector<'_, 'tcx>,
    adt: AdtDef<'tcx>,
    args: GenericArgsRef<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    let of = c.data(args.type_at(0), unexposed)?;
    let field = |name: &str| Field { name: name.into(), ident: name.into(), shape: of.clone() };
    let fields = vec![field("start"), field("end")];
    let (kind, path) = if c.is_inclusive(adt) {
        (PlainKind::RangeInclusive, "rt::ops::RangeInclusive".into())
    } else {
        (PlainKind::Range, "rt::ops::Range".into())
    };
    let variant = Variant { name: String::new(), path, fields };
    Some(Shape::Plain(Plain { kind, of: Vec::new(), is_packed: false, variants: vec![variant] }))
}

/// One inside of data of any size.
pub fn look<'tcx>(
    c: &Collector<'_, 'tcx>,
    args: GenericArgsRef<'tcx>,
    added: &mut Added<'tcx>,
) -> Result<Data, NotData<'tcx>> {
    let of = c.look(args.type_at(0), added)?;
    Ok(Data::Tuple(vec![of.clone(), of]))
}
