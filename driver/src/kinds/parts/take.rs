//! Enums whose variants hold objects, borrows or values of Blood. Such an enum is an object, and its method `variant` takes
//! it apart. What that gives stands only there.

use crate::erased;
use crate::generic;
use crate::marks::ExposedType;
use crate::reasons;
use crate::subset::{Collector, Field, Plain, PlainKind, Refusal, Shape, Variant, last};
use crate::traits::Method;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty, TyCtxt};

/// Takes an enum apart that is an object.
pub const VARIANT: &str = "variant";

/// The method that takes `t` apart, if it is an enum: `from` of the trait `From`.
pub fn find<'tcx>(tcx: TyCtxt<'tcx>, from: DefId, t: &ExposedType) -> Option<Result<Method<'tcx>, String>> {
    let of = t.ty(tcx).ty_adt_def()?;
    // One that has no data is made by nobody, and a union says nothing of what it is.
    (of.is_enum() && !of.variants().is_empty()).then(|| itself(tcx, from, t))
}

/// `from` of the `impl` that gives a value of `t` back as it is.
fn itself<'tcx>(tcx: TyCtxt<'tcx>, from: DefId, t: &ExposedType) -> Result<Method<'tcx>, String> {
    let is_itself = |of: &DefId| {
        let of = tcx.impl_trait_ref(*of).instantiate_identity();
        of.self_ty().is_param(0) && of.args.type_at(1) == of.self_ty()
    };
    let of = tcx
        .trait_impls_of(from)
        .blanket_impls()
        .iter()
        .copied()
        .find(is_itself)
        .ok_or("`From` is not what it was")?;
    let method = tcx.associated_items(of).in_definition_order().next().expect("its one method").def_id;
    let lifetime = |p: &ty::GenericParamDef| {
        ty::Region::new_late_param(tcx, method, ty::LateParamRegionKind::Named(p.def_id)).into()
    };
    let args = erased::arguments(tcx, t.named(), |_| erased::WORDS, lifetime);
    let ty = tcx.type_of(t.named()).instantiate(tcx, args);
    Ok((method, tcx.mk_args(&[ty.into()])))
}

/// The variants of the enum `ty`, which is the object `owner`, each with what it holds.
pub fn result<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    owner: &ExposedType,
) -> Result<Shape, Refusal<'tcx>> {
    let tcx = c.tcx;
    let refuse = |why: String| Err(Refusal::of(ty, why));
    let ty::Adt(adt, args) = *ty.kind() else { unreachable!("an enum") };
    if reasons::is_import() && c.has_unstable_variants(adt) {
        return refuse(reasons::UNSTABLE_VARIANTS.into());
    }
    // Inside of the enum's own type, where no type of the crate can be. Blood knows the module from the type.
    let name = format!("{}.Variant", last(owner.name.as_str()));
    let mut variants = Vec::new();
    for variant in adt.variants() {
        let of = variant.ident(tcx);
        if variant.is_field_list_non_exhaustive() {
            return refuse(format!("may get more fields in `{of}`, as the crate says"));
        }
        let mut fields = Vec::new();
        for field in &variant.fields {
            let part = generic::normalized(tcx, adt.did(), field.ty(tcx, args));
            let shape = c.result(part).map_err(|Refusal { ty: part, why }| {
                Refusal::of(ty, format!("holds a `{part}` in `{of}`, which {why}"))
            })?;
            if shape.lent_mut().is_some() {
                return refuse(format!(
                    "holds the `&mut` `{part}` in `{of}`, which crosses alone or in an `Option`"
                ));
            }
            if let Shape::Nested(_) = shape.optional().unwrap_or(&shape) {
                return refuse(format!("holds a `{part}` in `{of}`, which is data of any size"));
            }
            fields.push(Field { name: field.name.to_string(), ident: field.ident(tcx).to_string(), shape });
        }
        let path = format!("{}::{of}", c.paths[&owner.named()]);
        variants.push(Variant { name: variant.name.to_string(), path, fields });
    }
    Ok(Shape::Plain(Plain { kind: PlainKind::Parts(name), variants }))
}
