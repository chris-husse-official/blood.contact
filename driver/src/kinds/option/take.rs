//! `Option` of whatever crosses. As a parameter it holds data, an object, a `&` of an object, a text or a slice; as a result
//! whatever a result can be.

use crate::kinds::data::{Added, Data, NotData};
use crate::kinds::plain::take as plain;
use crate::reasons;
use crate::subset::{Collector, Field, Plain, PlainKind, Refusal, Shape, Variant};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{AdtDef, GenericArgsRef, Ty};
use rustc_span::sym;

impl<'tcx> Collector<'_, 'tcx> {
    pub fn is_option(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Option, adt.did())
    }
}

pub fn option(some: Shape) -> Shape {
    let variant = |name: &str, fields| Variant {
        name: name.into(),
        path: format!("rt::option::Option::{name}"),
        fields,
    };
    let some = Field { name: "0".into(), ident: "0".into(), shape: some };
    Shape::Plain(Plain {
        kind: PlainKind::Option,
        variants: vec![variant("None", Vec::new()), variant("Some", vec![some])],
    })
}

/// One of plain data.
pub fn data<'tcx>(
    c: &Collector<'_, 'tcx>,
    args: GenericArgsRef<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    Some(option(c.data(args.type_at(0), unexposed)?))
}

/// One inside of data of any size.
pub fn look<'tcx>(
    c: &Collector<'_, 'tcx>,
    args: GenericArgsRef<'tcx>,
    added: &mut Added<'tcx>,
) -> Result<Data, NotData<'tcx>> {
    Ok(Data::Option(Box::new(c.look(args.type_at(0), added)?)))
}

/// One of anything that crosses.
pub fn shape<'tcx>(c: &Collector<'_, 'tcx>, args: GenericArgsRef<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    Ok(option(c.shape(args.type_at(0))?))
}

/// One that holds `some`.
pub fn parameter<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    some: &Shape,
    shape: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    const COPIED: &str = "borrows what crosses as a copy: take the value without the `&`";
    if let Shape::Nested(_) = some {
        return Err(Refusal::of(ty, reasons::advised(COPIED)));
    }
    match shape.optional() {
        None => plain::parameter(c, ty, shape),
        Some(Shape::Slice { mutable: true, .. } | Shape::Ref { mutable: true, .. }) => {
            Err(Refusal::of(ty, "holds a `&mut`, and Blood lends nothing to be changed inside an `Option`"))
        }
        Some(Shape::Ref { to, .. }) if !matches!(**to, Shape::Object(_)) => Err(Refusal::of(ty, reasons::advised(COPIED))),
        Some(_) => Ok(shape.clone()),
    }
}

pub fn result<'tcx>(c: &Collector<'_, 'tcx>, args: GenericArgsRef<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    Ok(option(c.result(args.type_at(0))?))
}
