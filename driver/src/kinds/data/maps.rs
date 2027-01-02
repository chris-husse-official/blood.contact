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

const NO_HASHER: &str = "crosses to Blood only, as its hasher has no `Default`, so Rust cannot make one from what Blood sends: \
     take a `Vec` of pairs, or derive `Default` for the hasher";

pub fn no_hasher() -> &'static str {
    reasons::advised(NO_HASHER)
}

const NO_KEY: &str = "cannot be a key in Blood: a key is a number, a `char`, a text, or made of these";

const ARRAY_INSIDE: &str = "cannot be a key in Blood: in a struct or an enum of it is an array inside of an `Option`, a tuple or \
     the like. Make the array a field of its own";

/// Where a part of a key is.
#[derive(Clone, Copy, PartialEq)]
enum Within {
    /// In no struct or enum: an array is a list for Blood there.
    Key,
    /// A field of one. What Blood derives for it goes through an array by itself.
    Field,
    /// Inside of something in a field. Blood has no `std.Hash` and no `std.Ord` of an array there.
    Part,
}

/// The key as Blood has it: an array of Blood has no `std.Hash` and no `std.Ord`, and a list has both.
pub fn as_key(key: Data) -> Data {
    let inside = |of: Box<Data>| Box::new(as_key(*of));
    match key {
        Data::Array(of, len) => Data::Listed(inside(of), len),
        Data::List { of, flat } => Data::List { of: inside(of), flat },
        Data::Boxed(of) => Data::Boxed(inside(of)),
        Data::Option(of) => Data::Option(inside(of)),
        Data::Result(ok, error) => Data::Result(inside(ok), inside(error)),
        Data::Tuple(parts) => Data::Tuple(parts.into_iter().map(as_key).collect()),
        Data::Map { key, value, sorted } => Data::Map { key, value: inside(value), sorted },
        other => other,
    }
}

impl DataTypes<'_> {
    /// Why Blood cannot look the value up, if so. `named` gets the types that it is made of.
    fn no_key(&self, key: &Data, within: Within, named: &mut HashSet<String>) -> Option<&'static str> {
        let part = if within == Within::Key { Within::Key } else { Within::Part };
        match key {
            Data::Unit | Data::Scalar(_) | Data::Ordering | Data::String | Data::OsPath => None,
            Data::Array(..) if within == Within::Part => Some(ARRAY_INSIDE),
            Data::Array(of, _) => self.no_key(of, within, named),
            Data::Tuple(parts) => parts.iter().find_map(|one| self.no_key(one, part, named)),
            Data::Option(of) | Data::Boxed(of) | Data::List { of, .. } | Data::Listed(of, _) | Data::Set { of, sorted: true } => {
                self.no_key(of, part, named)
            }
            Data::Result(a, b) | Data::Map { key: a, value: b, sorted: true } => {
                self.no_key(a, part, named).or_else(|| self.no_key(b, part, named))
            }
            Data::Named(name) => {
                if !named.insert(name.clone()) {
                    return None;
                }
                // It is not there while its own fields are looked at: a type that is a key inside itself.
                let Some((_, known)) = self.definitions.iter().find(|(_, d)| d.name == *name) else { return Some(NO_KEY) };
                let mut fields = known.variants.iter().flat_map(|v| &v.fields);
                fields.find_map(|(_, _, data)| self.no_key(data, Within::Field, named))
            }
            Data::Bound(_) | Data::Map { .. } | Data::Set { .. } | Data::Object { .. } => Some(NO_KEY),
        }
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// A map of the standard library.
    pub fn look_std_map(
        &self,
        args: GenericArgsRef<'tcx>,
        sorted: bool,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        if !sorted {
            self.add_hasher(args.type_at(2), added);
        }
        let key = self.key(args.type_at(0), added)?;
        let value = Box::new(self.look(args.type_at(1), added)?);
        // Blood's `Map` has only values that may be dropped anywhere, and its `BTreeMap` has any.
        let sorted = sorted || value.moves();
        Ok(Data::Map { key, value, sorted })
    }

    /// A set of the standard library.
    pub fn look_std_set(
        &self,
        args: GenericArgsRef<'tcx>,
        sorted: bool,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        if !sorted {
            self.add_hasher(args.type_at(1), added);
        }
        Ok(Data::Set { of: self.key(args.type_at(0), added)?, sorted })
    }

    fn add_hasher(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) {
        self.add_foreign(ty, Foreign::Hasher { source: self.source(ty), is_made: self.has_default(ty) }, added);
    }

    /// Whether it is a map or a set with a hasher that Rust cannot make: a result can have it, and nothing that Blood gives.
    pub fn has_hasher_of_its_own(&self, ty: Ty<'tcx>) -> bool {
        let ty::Adt(adt, args) = *ty.kind() else { return false };
        let is = |name| self.tcx.is_diagnostic_item(name, adt.did());
        let hasher = if is(sym::HashMap) { 2 } else if is(sym::HashSet) { 1 } else { return false };
        !self.has_default(args.type_at(hasher))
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
        if let Some(why) = known.no_key(&key, Within::Key, &mut named) {
            return Err(NotData::of(ty, why));
        }
        for (_, definition) in &mut known.definitions {
            definition.is_key |= named.contains(&definition.name);
        }
        Ok(Box::new(as_key(key)))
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
                let value = Box::new(self.look(value, added)?);
                if value.moves() {
                    return Err(NotData::of(ty, "has objects in it, and is no map of the standard library"));
                }
                Ok(Data::Map { key, value, sorted: false })
            }),
        )
    }
}
