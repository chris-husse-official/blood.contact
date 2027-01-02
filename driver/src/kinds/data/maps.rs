//! Maps and sets: those of the standard library, whatever behaves like a map, and what can be a key.

use super::types::{Added, Data, DataTypes, Foreign, NotData};
use crate::generic;
use crate::reasons;
use crate::subset::Collector;
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{self, GenericArgsRef, Ty, TypingEnv};
use rustc_span::sym;
use rustc_trait_selection::infer::InferCtxtExt;
use std::collections::HashSet;

const NO_HASHER: &str = "has a hasher with no `Default`, so Rust cannot make one from what Blood sends: take a `Vec` of \
     pairs, or derive `Default` for the hasher";

pub fn no_hasher() -> &'static str {
    reasons::advised(NO_HASHER)
}

const NO_KEY: &str = "cannot be a key in Blood: a key is a number, a `char`, a text, or made of these";

impl DataTypes<'_> {
    /// Whether Blood can look the value up. `named` gets the types that it is made of.
    pub fn can_be_key(&self, key: &Data, named: &mut HashSet<String>) -> bool {
        match key {
            Data::Scalar(name) => !name.starts_with('f'),
            Data::Unit | Data::String => true,
            Data::Tuple(parts) => parts.iter().all(|part| self.can_be_key(part, named)),
            Data::Option(of) | Data::Boxed(of) | Data::List { of, .. } => self.can_be_key(of, named),
            Data::Result(ok, error) => self.can_be_key(ok, named) && self.can_be_key(error, named),
            Data::Named(name) => {
                if !named.insert(name.clone()) {
                    return true;
                }
                // It is not there while its own fields are looked at: a type that is a key inside itself.
                let known = self.definitions.iter().find(|(_, d)| d.name == *name);
                known.is_some_and(|(_, d)| {
                    let mut fields = d.variants.iter().flat_map(|v| &v.fields);
                    fields.all(|(_, _, data)| self.can_be_key(data, named))
                })
            }
            _ => false,
        }
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// A map of the standard library.
    pub fn look_std_map(
        &self,
        ty: Ty<'tcx>,
        args: GenericArgsRef<'tcx>,
        sorted: bool,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        if !sorted && !self.has_default(args.type_at(2)) {
            return Err(NotData::of(ty, no_hasher()));
        }
        let key = self.key(args.type_at(0), added)?;
        Ok(Data::Map { key, value: Box::new(self.look(args.type_at(1), added)?), sorted })
    }

    /// A set of the standard library.
    pub fn look_std_set(
        &self,
        ty: Ty<'tcx>,
        args: GenericArgsRef<'tcx>,
        sorted: bool,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        if !sorted && !self.has_default(args.type_at(1)) {
            return Err(NotData::of(ty, no_hasher()));
        }
        Ok(Data::Set { of: self.key(args.type_at(0), added)?, sorted })
    }

    /// Whether Rust can make a value of the type by itself.
    pub fn has_default(&self, ty: Ty<'tcx>) -> bool {
        let env = TypingEnv::fully_monomorphized();
        let default = self.tcx.get_diagnostic_item(sym::Default);
        default.is_some_and(|default| generic::implements(self.tcx, env, default, ty))
    }

    /// A key of a map or an element of a set.
    pub fn key(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Result<Box<Data>, NotData<'tcx>> {
        let key = self.look(ty, added)?;
        let mut known = self.data.borrow_mut();
        let mut named = HashSet::new();
        if !known.can_be_key(&key, &mut named) {
            return Err(NotData::of(ty, NO_KEY));
        }
        for (_, definition) in &mut known.definitions {
            definition.is_key |= named.contains(&definition.name);
        }
        Ok(Box::new(key))
    }

    /// The type as a map, if it behaves like one: a loop over `&T` gives `(&K, &V)`, and `T` can be collected from
    /// `(K, V)`. That is what `serde_json::Map` and `indexmap::IndexMap` have in common.
    pub fn look_map(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Option<Result<Data, NotData<'tcx>>> {
        let tcx = self.tcx;
        let env = TypingEnv::fully_monomorphized();
        let into_iterator = tcx.get_diagnostic_item(sym::IntoIterator)?;
        let from_iterator = tcx.get_diagnostic_item(sym::FromIterator)?;
        let (infcx, param_env) = tcx.infer_ctxt().build_with_typing_env(env);
        let by_ref = Ty::new_imm_ref(tcx, tcx.lifetimes.re_erased, ty);
        if !infcx.type_implements_trait(into_iterator, [by_ref], param_env).must_apply_modulo_regions() {
            return None;
        }
        let item = tcx
            .associated_items(into_iterator)
            .in_definition_order()
            .find(|item| item.name() == sym::Item)?
            .def_id;
        let entry = Ty::new_projection(tcx, item, [by_ref]);
        let entry = tcx.try_normalize_erasing_regions(env, entry).ok()?;
        let ty::Tuple(parts) = entry.kind() else { return None };
        let [key, value] = parts[..] else { return None };
        let (ty::Ref(_, key, _), ty::Ref(_, value, _)) = (key.kind(), value.kind()) else { return None };
        let (key, value) = (*key, *value);
        let pair = Ty::new_tup(tcx, &[key, value]);
        if !infcx.type_implements_trait(from_iterator, [ty, pair], param_env).must_apply_modulo_regions() {
            return None;
        }
        // Before the parts: the value may hold the map.
        let foreign =
            Foreign::Map { source: self.source(ty), key: self.source(key), value: self.source(value) };
        self.add_foreign(ty, foreign, added);
        Some(
            self.key(key, added).and_then(|key| {
                Ok(Data::Map { key, value: Box::new(self.look(value, added)?), sorted: false })
            }),
        )
    }
}
