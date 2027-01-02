//! `Option` of whatever crosses. As a parameter it holds data, an object, a `&` of an object, a text or a slice; as a result
//! whatever a result can be.

use crate::kinds::data::{Added, Data, Nested, NotData, Passed};
use crate::kinds::object::listed;
use crate::kinds::plain::take as plain;
use crate::subset::{Collector, Field, Plain, PlainKind, Refusal, Shape, Variant};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty};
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
        of: Vec::new(),
        is_packed: false,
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
    if let Shape::Nested(_) = some {
        return lent_data(c, ty);
    }
    match shape.optional() {
        None => plain::parameter(c, ty, shape),
        // Blood has a form of the function without it: see `without.blood`.
        Some(Shape::Ref { mutable: true, to }) => {
            let ty::Adt(_, args) = *ty.kind() else { unreachable!("an `Option`") };
            Ok(option(c.changed_parameter(args.type_at(0), to, some)?))
        }
        Some(Shape::Ref { to, .. }) if matches!(**to, Shape::Element { .. }) => Ok(shape.clone()),
        Some(Shape::Ref { to, .. }) if !matches!(**to, Shape::Object(_)) => lent_data(c, ty),
        Some(_) => listed::parameter(c, ty, shape).map(|()| shape.clone()),
    }
}

/// An `Option` of a `&` to data, or to a slice of it: the whole crosses as a copy, and Rust gets a `&` to what is in that.
fn lent_data<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    let refused = || Refusal::of(ty, "borrows what crosses as a copy: take the value without the `&`");
    let ty::Adt(_, args) = *ty.kind() else { unreachable!("an `Option`") };
    let ty::Ref(_, to, _) = *args.type_at(0).kind() else { return Err(refused()) };
    let (owned, source, passed) = match *to.kind() {
        ty::Slice(of) => {
            let data = c.data_type(of).map(|data| Data::List { flat: c.is_flat(of, &data), of: Box::new(data) });
            (data, format!("rt::vec::Vec<{}>", c.source(of)), Passed::AsOptionalDeref)
        }
        _ => (c.data_type(to), c.source(to), Passed::AsOptionalRef),
    };
    let data = owned.ok().filter(|data| !data.moves()).ok_or_else(refused)?;
    let source = format!("rt::option::Option<{source}>");
    Ok(Shape::Nested(Nested { data: Data::Option(Box::new(data)), source, passed, is_deep: false }))
}

pub fn result<'tcx>(c: &Collector<'_, 'tcx>, args: GenericArgsRef<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    let some = c.result(args.type_at(0))?;
    Ok(option(some))
}
