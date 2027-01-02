//! Structs and enums that are data, with and without a mark of their own.

use super::types::{Added, Data, Definition, NotData, Variant};
use crate::erased;
use crate::kinds::element::take as element;
use crate::marks::{ExposedType, Methods};
use crate::reasons;
use crate::subset::{Collector, Shape};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{AdtDef, GenericArgsRef, Ty, TypingEnv};
use rustc_span::{DUMMY_SP, Span, Symbol};

const HIDES: &str = "has a private field, so Blood cannot see into it";

impl<'tcx> Collector<'_, 'tcx> {
    pub fn look_adt(
        &self,
        ty: Ty<'tcx>,
        adt: AdtDef<'tcx>,
        args: GenericArgsRef<'tcx>,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        let tcx = self.tcx;
        if let Some(name) = self.data.borrow().names.get(&ty) {
            return Ok(Data::Named(name.clone()));
        }
        let refuse = |why: &'static str| Err(NotData::of(ty, why));
        let exposed = self.exposed_as(ty);
        if args.regions().next().is_some() {
            return refuse("has a lifetime parameter, so it holds a borrow");
        }
        if exposed.is_none()
            && let Some(map) = self.look_map(ty, added)
        {
            return map;
        }
        let refused = if erased::parameter(tcx, ty).is_some() {
            Some(element::NO_DATA)
        } else if adt.is_union() {
            Some("is a union")
        } else if adt.repr().packed() && !self.has_copied_fields(adt, args) {
            Some(reasons::packed())
        } else if !self.is_nameable(adt) {
            Some("is private to its crate")
        } else if adt.has_dtor(tcx) {
            Some("does something when it is dropped, so a copy is not the same")
        } else if adt.is_struct() && adt.non_enum_variant().fields.iter().any(|f| !f.vis.is_public()) {
            Some(HIDES)
        } else if adt.variants().iter().any(|v| v.is_field_list_non_exhaustive()) {
            Some(reasons::no_fields_known())
        } else {
            None
        };
        if let Some(why) = refused {
            return refuse(why);
        }
        let is_reached = {
            let mut known = self.data.borrow_mut();
            if exposed.is_none() && known.reaching && !known.reached.contains(&adt.did()) {
                known.reached.push(adt.did());
            }
            known.reaching || self.generic_data.contains(&adt.did())
        };
        if exposed.is_none() && !is_reached {
            return Err(NotData::of(ty, self.how_to_expose(adt.did())));
        }
        let is_known = self.has_all_variants(adt) || is_reached || exposed.is_some_and(|t| t.is_open());
        if adt.is_variant_list_non_exhaustive() && !is_known {
            return refuse(reasons::no_variants_known());
        }

        // The name first, because the fields may lead back here.
        let mut name = exposed.map_or(tcx.item_name(adt.did()), |t| t.name).to_string();
        for arg in args.types().filter(|_| exposed.is_none()) {
            let part = self.look(arg, added)?;
            name = format!("{name}_{}", part.name());
        }
        // An argument may have led back here, too, and then all is done.
        if self.data.borrow().names.contains_key(&ty) {
            return Ok(Data::Named(name));
        }
        self.data.borrow_mut().names.insert(ty, name.clone());
        added.names.push(ty);
        let mut variants = Vec::new();
        for variant in adt.variants() {
            let mut fields = Vec::new();
            for field in &variant.fields {
                let field_type = field.ty(tcx, args);
                let field_type = tcx
                    .try_normalize_erasing_regions(TypingEnv::fully_monomorphized(), field_type)
                    .unwrap_or(field_type);
                let data = self.look(field_type, added).and_then(|data| self.check_field(field_type, data)).map_err(|mut why| {
                    let owner = tcx.item_name(adt.did());
                    why.path.push(if adt.is_enum() {
                        format!("{owner}::{}.{}", variant.name, field.name)
                    } else {
                        format!("{owner}.{}", field.name)
                    });
                    self.data.borrow_mut().refused.insert(ty, why.clone());
                    why
                })?;
                fields.push((field.name.to_string(), field.ident(tcx).to_string(), data));
            }
            let ident = if adt.is_enum() { variant.ident(tcx).to_string() } else { String::new() };
            variants.push(Variant { name: variant.name.to_string(), ident, fields });
        }
        let definition = Definition {
            name: name.clone(),
            source: self.source(ty),
            is_enum: adt.is_enum(),
            variants,
            is_open: adt.is_variant_list_non_exhaustive() && !adt.did().is_local(),
            is_packed: adt.repr().packed(),
            is_flat: self.is_flat(ty, &Data::Named(name.clone())),
            is_recursive: false,
            is_key: false,
        };
        self.data.borrow_mut().definitions.push((ty, definition));
        Ok(Data::Named(name))
    }

    /// Whether each field is `Copy`, so that it can be read where it has no alignment.
    pub fn has_copied_fields(&self, adt: AdtDef<'tcx>, args: GenericArgsRef<'tcx>) -> bool {
        let env = TypingEnv::fully_monomorphized();
        adt.all_fields().all(|field| self.tcx.type_is_copy_modulo_regions(env, field.ty(self.tcx, args)))
    }

    /// What the struct or enum `ty` consists of, which [`Self::data_type`] has accepted.
    pub fn definition(&self, ty: Ty<'tcx>) -> Definition {
        let known = self.data.borrow();
        known.definitions.iter().find(|(other, _)| *other == ty).expect("known").1.clone()
    }

    pub fn definitions(&self) -> Vec<Definition> {
        self.data.borrow().definitions.iter().map(|(_, definition)| definition.clone()).collect()
    }

    /// The types that a generic type has become. Each has a name made from the arguments.
    pub fn generic_definitions(&self, types: &[Shape]) -> Vec<Definition> {
        let known = self.data.borrow();
        let generic = known.definitions.iter().filter(|(ty, _)| self.exposed_as(*ty).is_none());
        let mut found: Vec<Definition> = Vec::new();
        for (ty, definition) in generic {
            let is_taken = |other: &Shape| other.type_name() == Some(&definition.name);
            if types.iter().any(is_taken) || found.iter().any(|other| other.name == definition.name) {
                let message = format!(
                    "needs the name `{}` in Blood, which another type has: give it one of its own, as in \
                     `#[blood::expose] pub type Other = {ty};`",
                    definition.name
                );
                self.error(DUMMY_SP, &ty.to_string(), &message);
            }
            found.push(definition.clone());
        }
        found
    }
}

/// A type without a mark that one marked as `data` reaches, as if it had that mark: `name` and `span` are for messages.
pub fn without_mark(item: DefId, name: Symbol, span: Span) -> ExposedType {
    ExposedType {
        item,
        pointer: None,
        alias: None,
        name,
        span,
        methods: Methods::None,
        traits: Vec::new(),
        elements: Vec::new(),
        with: Vec::new(),
        is_exact: false,
        is_data: false,
        has_owner: false,
        is_given: false,
    }
}

impl ExposedType {
    /// Whether it may be an enum to which its crate can add variants.
    pub fn is_open(&self) -> bool {
        self.is_data || matches!(self.methods, Methods::None)
    }
}
