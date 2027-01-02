//! Structs and enums of data that cross as words, and `Bound`. They may be parameters and results, also behind a `&`, and a
//! part of anything. With an object or a borrow in it, a struct is none. One with a value of a type parameter in it is a struct
//! or an enum of Blood's with that parameter: it moves as a whole, and crosses where a tuple with such a value does.

use crate::borrows;
use crate::kinds::data::{Added, Data, NotData, Passed, take as data_take};
use crate::kinds::rows::{Collection, take::{self as rows, STAYS_IN_RUST}};
use crate::reasons;
use crate::subset::{CHANGES_A_COPY, Collector, Field, Plain, PlainKind, Refusal, STAYS, Shape, Variant, plain_parts};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, TyCtxt};
use rustc_span::sym;

pub const HOLDS_MORE: &str =
    "holds an object, a borrow or a value of a type parameter, which only a result can do";

const OBJECT_IN_BOUND: &str = "is an object in a `Bound`: an end of a range is a value";

/// A struct or an enum.
pub fn data<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    adt: AdtDef<'tcx>,
    args: GenericArgsRef<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    let tcx = c.tcx;
    // What has a lifetime holds a borrow somewhere, and that is no data.
    let has_lifetime = !borrows::lifetimes(tcx, ty).is_empty();
    let is_open = adt.is_variant_list_non_exhaustive() && !c.has_all_variants(adt);
    if adt.is_union() || has_lifetime || adt.has_dtor(tcx) || is_open {
        return None;
    }
    let (name, path, of) = match c.exposed_with(ty) {
        Some((exposed, of)) => {
            let of = of.iter().map(|p| Some(c.scope.get(*p)?.to_string())).collect::<Option<_>>()?;
            (exposed.name.to_string(), c.paths[&exposed.named()].clone(), of)
        }
        None if !args.is_empty() || !c.is_nameable(adt) => return None,
        None => {
            unexposed.push(adt.did());
            Default::default()
        }
    };
    let mut variants = Vec::new();
    for variant in adt.variants() {
        if variant.is_field_list_non_exhaustive() {
            return None;
        }
        let mut fields = Vec::new();
        for field in &variant.fields {
            if !adt.is_enum() && !field.vis.is_public() {
                return None;
            }
            // It is the same wherever it stands.
            let shape = c.beside_values(false, || c.data(field.ty(tcx, args), unexposed))?;
            fields.push(Field { name: field.name.to_string(), ident: field.ident(tcx).to_string(), shape });
        }
        let path = if adt.is_enum() { format!("{path}::{}", variant.ident(tcx)) } else { path.clone() };
        variants.push(Variant { name: variant.name.to_string(), path, fields });
    }
    let kind = if adt.is_enum() { PlainKind::Enum(name) } else { PlainKind::Struct(name) };
    Some(Shape::Plain(Plain { kind, of, is_packed: adt.repr().packed(), variants }))
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether Blood may know the variants of an enum that may get more: an import is built for the one version that it
    /// names, and a new one is a new library. But a value must not be one that only the standard library can name.
    pub fn has_all_variants(&self, adt: AdtDef<'tcx>) -> bool {
        reasons::is_import() && !self.has_unstable_variants(adt)
    }

    /// `ErrorKind` has some that only the standard library can name, and Blood would have no answer for a value that is one.
    /// Whoever writes a bridge can turn their features on.
    pub fn has_unstable_variants(&self, adt: AdtDef<'tcx>) -> bool {
        let is_unstable = |of| self.tcx.lookup_stability(of).is_some_and(|stability| stability.is_unstable());
        adt.variants().iter().any(|variant| is_unstable(variant.def_id))
    }
}

/// `core::ops::Bound`, where a range starts or ends. The compiler has no name of its own for it, but for the trait that
/// stands next to it.
pub fn bound_type(tcx: TyCtxt<'_>) -> Option<DefId> {
    let module = tcx.opt_parent(tcx.get_diagnostic_item(sym::RangeBounds)?)?;
    let all = tcx.module_children(module).iter().filter_map(|child| child.res.opt_def_id());
    all.into_iter().find(|item| tcx.opt_item_name(*item).is_some_and(|name| name.as_str() == "Bound"))
}

/// A `Bound`.
pub fn bound<'tcx>(
    c: &Collector<'_, 'tcx>,
    args: GenericArgsRef<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    let of = c.data(args.type_at(0), unexposed)?;
    let variant =
        |name: &str, fields| Variant { name: name.into(), path: format!("rt::ops::Bound::{name}"), fields };
    let at = || vec![Field { name: "0".into(), ident: "0".into(), shape: of.clone() }];
    let variants =
        vec![variant("Included", at()), variant("Excluded", at()), variant("Unbounded", Vec::new())];
    Some(Shape::Plain(Plain { kind: PlainKind::Bound, of: Vec::new(), is_packed: false, variants }))
}

/// A `Box` of what has a value of a type parameter in it, or of several such. Any other is data of any size.
pub fn boxed<'tcx>(c: &Collector<'_, 'tcx>, args: GenericArgsRef<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
    if !c.has_global_allocator(args.type_at(1)) || !rows::has_values(c, args.type_at(0)) {
        return None;
    }
    if let ty::Slice(of) = *args.type_at(0).kind() {
        return rows::data(c, Collection::Slice, of, unexposed);
    }
    let of = c.data(args.type_at(0), unexposed)?;
    Some(plain_parts(PlainKind::Boxed, vec![of]))
}

/// One inside of data of any size.
pub fn look_bound<'tcx>(c: &Collector<'_, 'tcx>, args: GenericArgsRef<'tcx>, added: &mut Added<'tcx>) -> Result<Data, NotData<'tcx>> {
    let of = c.look(args.type_at(0), added)?;
    // Blood's is `Copy` or not as a whole, and nothing takes one with an object.
    if of.has_object() { Err(NotData::of(args.type_at(0), OBJECT_IN_BOUND)) } else { Ok(Data::Bound(Box::new(of))) }
}

/// Any plain value as a parameter, also a tuple or an array.
pub fn parameter<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    if shape.owns_buffer() {
        // Next to a value of Blood's, its own text or list crosses as a copy of it.
        if shape.holds_element() && shape.is_given() {
            return Ok(shape.clone());
        }
        return data_take::parameter(c, ty, ty, Passed::ByValue);
    }
    if c.plain(ty).is_some() {
        return Ok(shape.clone());
    }
    data_take::parameter(c, ty, ty, Passed::ByValue)
}

/// The parameter `&of`, where `of` is the plain value `to`.
pub fn lent_parameter<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    of: Ty<'tcx>,
    to: &Shape,
    shape: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    if to.holds_element() {
        return Ok(shape.clone());
    }
    if to.owns_buffer() {
        return data_take::parameter(c, ty, of, Passed::ByRef);
    }
    if c.plain(ty.peel_refs()).is_some() {
        return Ok(shape.clone());
    }
    data_take::parameter(c, ty, of, Passed::ByRef)
}

/// The parameter `&mut` of the plain value `to`. Rust changes a copy of it, and Blood gets that back.
pub fn changed_parameter<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    to: &Shape,
    shape: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    let ty::Ref(_, of, _) = *ty.kind() else { unreachable!("only a borrow is lent") };
    // Where a range has got to, its two ends don't say.
    let is_unsaid = matches!(to, Shape::Plain(Plain { kind: PlainKind::RangeInclusive, .. }));
    if to.holds_element() || to.has_value() || is_unsaid {
        return Err(Refusal::of(ty, CHANGES_A_COPY));
    }
    if !to.owns_buffer() && c.plain(of).is_some() {
        return Ok(shape.clone());
    }
    let to = data_take::parameter(c, ty, of, Passed::ByValue)?;
    if matches!(&to, Shape::Nested(nested) if nested.data.moves()) {
        return Err(Refusal::of(ty, CHANGES_A_COPY));
    }
    Ok(Shape::Ref { mutable: true, to: Box::new(to) })
}

/// The result `&of`, where `of` is the plain value `to`: a copy of it.
pub fn lent_result<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    of: Ty<'tcx>,
    to: &Shape,
) -> Result<Shape, Refusal<'tcx>> {
    if to.holds_element() {
        Err(Refusal::of(ty, reasons::advised(STAYS_IN_RUST)))
    } else if to.has_value() {
        Err(Refusal::of(ty, reasons::advised(crate::kinds::serde::take::LENT)))
    } else if to.owns_buffer() {
        data_take::parameter(c, ty, of, Passed::ByRef).map_err(|_| Refusal::of(ty, reasons::advised(STAYS)))
    } else {
        copied(c, ty, of)
    }
}

/// The result `&of` of what is plain or `Copy`.
pub fn copied<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, of: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    let copied = c.result(of)?;
    if c.holds_unread(of) {
        return Err(Refusal::of(ty, reasons::packed()));
    }
    if copied.has_stream() {
        return Err(Refusal::of(ty, reasons::advised(STAYS)));
    }
    if holds_mut(&copied) || copied.opaque().is_some_and(|o| o.drop_symbol.is_some()) {
        return Err(Refusal::of(
            ty,
            reasons::advised("holds an object or a `&mut` that stays in Rust: return a `&` of the object"),
        ));
    }
    Ok(Shape::Copied(Box::new(copied)))
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether a packed struct is in the plain type whose fields nothing can read behind a `&`, as they are not `Copy`.
    pub fn holds_unread(&self, ty: Ty<'tcx>) -> bool {
        match *ty.kind() {
            ty::Adt(adt, args) if self.plain(ty).is_some_and(|shape| matches!(shape, Shape::Plain(_))) => {
                let is_unread = adt.repr().packed() && !self.has_copied_fields(adt, args);
                is_unread || adt.all_fields().any(|field| self.holds_unread(field.ty(self.tcx, args)))
            }
            ty::Tuple(parts) => parts.iter().any(|part| self.holds_unread(part)),
            ty::Array(of, _) => self.holds_unread(of),
            _ => false,
        }
    }
}

/// Whether it is a `&mut`, or has one in it. Behind a `&` there is only one to read through, which is no copy of it.
fn holds_mut(shape: &Shape) -> bool {
    match shape {
        Shape::Ref { mutable, .. } | Shape::Slice { mutable, .. } => *mutable,
        Shape::Plain(plain) => plain.shapes().any(holds_mut),
        Shape::Scalar(_)
        | Shape::Str
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Object(_)
        | Shape::Copied(_)
        | Shape::Element { .. }
        | Shape::Values { .. }
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => false,
    }
}
