//! One variant of an enum that is an object, made by Blood: `new_<variant>`, with what the variant holds. Anybody in Rust can
//! make one, unless the crate keeps that to itself. Each is described as if the crate had it, as in
//! [`crate::kinds::object::fields`].

use crate::generic;
use crate::kinds::object::fields::OpenField;
use crate::marks::ExposedType;
use crate::subset::{Collector, check_stable, snake};
use rustc_hir::def::CtorKind;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, VariantDef};

impl<'tcx> Collector<'_, 'tcx> {
    /// The variants that everybody can make.
    fn made_variants(&self, adt: AdtDef<'tcx>) -> impl Iterator<Item = &'tcx VariantDef> {
        let tcx = self.tcx;
        // What a crate does when the value goes away is for its own functions.
        let is_closed = adt.has_dtor(tcx);
        adt.variants().iter().filter(move |variant| {
            !is_closed
                && !variant.is_field_list_non_exhaustive()
                && !tcx.is_doc_hidden(variant.def_id)
                && check_stable(tcx, variant.def_id).is_ok()
                && variant.fields.iter().all(|field| !field.safety.is_unsafe())
        })
    }

    /// What each of them holds.
    fn parts_of(&self, adt: AdtDef<'tcx>, args: GenericArgsRef<'tcx>, variant: &VariantDef) -> Vec<Ty<'tcx>> {
        variant.fields.iter().map(|field| generic::normalized(self.tcx, adt.did(), field.ty(self.tcx, args))).collect()
    }

    /// The types through which a value of Blood's can get into the enum `ty`.
    pub fn held_types(&self, ty: Ty<'tcx>) -> Vec<Ty<'tcx>> {
        let ty::Adt(adt, args) = *ty.kind() else { return Vec::new() };
        let variants = self.made_variants(adt).map(|variant| self.parts_of(adt, args, variant));
        variants.filter(|parts| !parts.iter().any(|part| self.is_out_of_reach(*part))).flatten().collect()
    }

    /// Whether Blood can never have one: it borrows something, has fields that nobody sees, and no name in Blood. An `Entry` of a
    /// map consists of two such, so Blood makes none and puts no key into one.
    fn is_out_of_reach(&self, ty: Ty<'tcx>) -> bool {
        let ty::Adt(adt, args) = *ty.kind() else { return false };
        let borrows = args.regions().next().is_some();
        borrows && adt.all_fields().any(|field| !field.vis.is_public()) && self.exposed_with(ty).is_none()
    }

    /// The functions that make one of the enum `ty`, which `t` exposes, with `args` for what it is generic over.
    pub fn constructors(&self, t: &ExposedType, args: GenericArgsRef<'tcx>, ty: Ty<'tcx>) -> Vec<OpenField<'tcx>> {
        let ty::Adt(adt, of) = *ty.kind() else { return Vec::new() };
        let make = |variant: &'tcx VariantDef| {
            let path = format!("{}::{}", self.paths[&t.named()], variant.ident(self.tcx));
            let fields = || variant.fields.iter().enumerate();
            let names: Vec<_> = fields().map(|(i, _)| format!("a{i}")).collect();
            let given: Vec<_> = fields().map(|(i, field)| format!("{}: a{i}", field.ident(self.tcx))).collect();
            // A position is no name for a parameter.
            let is_named = variant.ctor_kind() != Some(CtorKind::Fn);
            let called = fields().map(|(i, field)| if is_named { field.name.to_string() } else { format!("f{i}") });
            OpenField {
                name: format!("new_{}", snake(variant.name.as_str())),
                args,
                parameters: called.zip(self.parts_of(adt, of, variant)).collect(),
                gives: ty,
                path: format!("(|{}| {path} {{ {} }})", names.join(", "), given.join(", ")),
                around: Default::default(),
            }
        };
        self.made_variants(adt).map(make).collect()
    }
}
