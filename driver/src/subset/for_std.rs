//! What a trait that the mark names gives to types of std with this one: `impl From<Rope> for String`, `impl Mul<Matrix> for f64`.
//!
//! Blood has these as functions of the exposed type, as those of std are nobody's to extend: `Rope.string_from(rope)`,
//! `Matrix.f64_mul(2.0, matrix)`. Their names say first for which type the trait is there.

use super::instances::{Found, Of, Offered, Fit, fit, lifetime};
use super::{Collector, paths};
use crate::erased;
use crate::marks::ExposedType;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ImplPolarity, Mutability, Ty};
use rustc_span::Symbol;

impl<'tcx> Collector<'_, 'tcx> {
    /// The methods of the trait `of` for each type of std that has it with `t`.
    pub(super) fn methods_for_std(&self, t: &ExposedType, of: DefId) -> Vec<Offered<'tcx>> {
        let tcx = self.tcx;
        let mut all = Vec::new();
        for method in tcx.associated_items(of).in_definition_order().filter(|item| item.is_fn()) {
            for (word, some) in self.instances_for_std(t, of, method.def_id) {
                let args = self.method_arguments(t, method, &some, &Vec::new());
                all.push(Offered { method, args, name: Symbol::intern(&format!("{word}_{}", method.name())), of: some.of, impls: some.impls });
            }
        }
        // Of those with one name, the first that can cross is there.
        all.sort_by_key(|some| some.name.as_str().to_string());
        all
    }

    /// Each such `impl`, with the word for its type. What only borrows is in front of what takes a value.
    pub(super) fn instances_for_std(&self, t: &ExposedType, trait_: DefId, item: DefId) -> Vec<(String, Found<'tcx>)> {
        let tcx = self.tcx;
        // Only the types of an import get methods: see [`crate::reasons::trait_of_other_type`].
        if self.import.is_some() || t.pointer.is_some() || tcx.generics_of(trait_).own_params.iter().filter(|p| !matches!(p.kind, ty::GenericParamDefKind::Lifetime)).count() < 2 {
            return Vec::new();
        }
        let own = erased::arguments(tcx, t.named(), |_| erased::WORDS, |p| lifetime(tcx, item, p.def_id).into());
        let ty = tcx.type_of(t.named()).instantiate(tcx, own);
        let mut found = Vec::new();
        for of in tcx.all_impls(trait_).filter(|of| tcx.impl_polarity(*of) == ImplPolarity::Positive) {
            let header = tcx.impl_trait_ref(of).instantiate_identity();
            let Some(with) = header.args.types().nth(1).map(Ty::peel_refs) else { continue };
            if !with.ty_adt_def().is_some_and(|adt| adt.did() == t.item) || !self.is_of_std(header.self_ty().peel_refs()) {
                continue;
            }
            let Fit::Yes(args) = fit(tcx, of, (with, ty), &Vec::new(), item, &Vec::new()) else { continue };
            let is_for = args.type_at(0);
            let Some(path) = self.path_of_std(is_for) else { continue };
            let word = match is_for.peel_refs() {
                is_for if self.is_cow(is_for) => "cow".into(),
                is_for => self.named_by(t, is_for),
            };
            let borrows = args.types().filter(|ty| ty.is_ref()).count();
            found.push((borrows, word, Found { args, of: Of { by: "", behind: 0, other: Some(Symbol::intern(&path)) }, impls: vec![of] }));
        }
        found.sort_by_key(|(borrows, ..)| std::cmp::Reverse(*borrows));
        found.into_iter().map(|(_, word, some)| (word, some)).collect()
    }

    fn is_cow(&self, ty: Ty<'tcx>) -> bool {
        ty.ty_adt_def().is_some_and(|adt| self.tcx.item_name(adt.did()).as_str() == "Cow")
    }

    /// Whether no crate can give the type a method.
    fn is_of_std(&self, ty: Ty<'tcx>) -> bool {
        match *ty.kind() {
            ty::Adt(adt, _) => ["std", "core", "alloc"].contains(&self.tcx.crate_name(adt.did().krate).as_str()),
            ty::Slice(_) | ty::Array(..) | ty::Tuple(_) => true,
            _ => ty.is_primitive() || ty.is_str(),
        }
    }

    /// How the wrappers write such a type.
    fn path_of_std(&self, ty: Ty<'tcx>) -> Option<String> {
        if let Some(path) = paths::spelled(self.tcx, ty).or_else(|| self.path_of(ty)) {
            return Some(path);
        }
        match *ty.kind() {
            ty::Ref(_, to, Mutability::Not) => Some(format!("&{}", self.path_of_std(to)?)),
            ty::Ref(_, to, Mutability::Mut) => Some(format!("&mut {}", self.path_of_std(to)?)),
            ty::Slice(of) => Some(format!("[{}]", self.path_of_std(of)?)),
            ty::Adt(adt, args) => {
                // Nobody can name the allocator, and nobody has to.
                let is_named = |arg: &ty::GenericArg<'tcx>| {
                    !arg.as_type().and_then(|ty| ty.ty_adt_def()).is_some_and(|adt| self.tcx.is_lang_item(adt.did(), LangItem::GlobalAlloc))
                };
                let of: Option<Vec<_>> = args.iter().filter(is_named).map(|arg| match arg.kind() {
                    ty::GenericArgKind::Lifetime(_) => Some("'_".to_string()),
                    ty::GenericArgKind::Type(ty) => self.path_of_std(ty),
                    ty::GenericArgKind::Const(_) => None,
                }).collect();
                let of = of?;
                let path = format!("rt::{}", paths::path_in(self.tcx, adt.did()).1);
                Some(if of.is_empty() { path } else { format!("{path}<{}>", of.join(", ")) })
            }
            _ => None,
        }
    }
}
