//! What a generic type and each function that has one in its signature ask of the values that Blood puts there.
//!
//! A value brings along what it can do when it goes into Rust, and it is the container that says what this is. So a
//! function that needs more of the values than one of its containers asks for cannot cross.

use super::{Collector, NOT_FILLED};
use crate::erased::{self, Needs, Parameter};
use crate::generic;
use crate::marks::{ExposedType, Methods};
use crate::traits::Method;
use rustc_hir::Mutability;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, GenericArgsRef, Ty};
use std::collections::HashSet;

/// How many types one may be made of.
const MOST_SEEN: usize = 1000;

impl<'tcx> Collector<'_, 'tcx> {
    /// Settles what the values in the type have: what the `pub type` says, what the methods need that take a value,
    /// and what every method needs that is listed by name.
    pub(super) fn set_elements(&mut self, t: &ExposedType) {
        if t.elements.is_empty() {
            return;
        }
        let tcx = self.tcx;
        let mut all = match erased::written(tcx, t) {
            Ok(needs) => needs,
            Err(why) => return self.error(t.span, t.name.as_str(), &format!("cannot be exposed: {why}")),
        };
        self.scope = t.elements.clone();
        let items = tcx.inherent_impls(t.item).iter();
        for method in items.flat_map(|i| tcx.associated_items(*i).in_definition_order()) {
            if !method.is_fn() || !tcx.visibility(method.def_id).is_public() {
                continue;
            }
            let Some(Ok(args)) = self.arguments(t, method.def_id) else { continue };
            let is_listed = match &t.methods {
                Methods::Listed(names) => names.iter().any(|n| n.name == method.name()),
                _ => {
                    let signature = tcx.fn_sig(method.def_id).instantiate(tcx, args).skip_binder();
                    erased::takes_value(tcx, signature.inputs())
                }
            };
            if is_listed && let Ok(needs) = erased::needs_of(tcx, method.def_id, args) {
                all.extend(needs.into_iter().filter(|(p, _)| *p < t.elements.len()));
            }
        }
        self.elements.insert(t.name, all);
    }

    /// What `method` calls its parameters and those of its `impl`: see [`generic::arguments`]. One of its own is a new
    /// parameter for Blood if it can be, and else one of the type's, like the type of the key that `get` looks for.
    pub(super) fn arguments(
        &self,
        t: &ExposedType,
        method: DefId,
    ) -> Option<Result<GenericArgsRef<'tcx>, String>> {
        if self.asks_serde(method) {
            // Its own parameters stand for themselves: see `values.rs`.
            return generic::arguments(self.tcx, t, method);
        }
        let own = erased::type_parameters(self.tcx, method);
        let args = match generic::arguments(self.tcx, t, method)? {
            Ok(args) if !own.is_empty() => args,
            other => return Some(other),
        };
        let count = t.elements.len();
        let fresh = erased::with_own(self.tcx, method, args, |j| count + j);
        let found =
            std::iter::once(fresh).chain((0..count).map(|p| erased::with_own(self.tcx, method, args, |_| p)));
        Some(found.flatten().find(|args| erased::holds(self.tcx, method, args)).ok_or(NOT_FILLED.into()))
    }

    /// The type parameters of a function that Blood calls with `args`, with what each needs.
    pub(super) fn elements_of(
        &self,
        (item, args): Method<'tcx>,
        is_of_trait: bool,
        signature: FnSig<'tcx>,
    ) -> Result<Vec<Parameter>, String> {
        let tcx = self.tcx;
        if self.scope.is_empty() {
            return Ok(Vec::new());
        }
        // A method of a trait has no more bounds than its `impl`, except on parameters that the wrapper gives.
        let mut needs = erased::needs_of(tcx, if is_of_trait { tcx.parent(item) } else { item }, args)?;
        let future_gives = self.future_output(item, signature.output());
        let output = future_gives.unwrap_or(signature.output());
        for (name, has, of) in self.containers(&[output]) {
            // What the type can make a value with stays in it, and only what asks for the same may touch it then.
            let is_missing = |n: &&(usize, _)| n.1 == "read" && of.contains(&n.0) && !has.contains(*n);
            if let Some((p, need)) = needs.iter().find(is_missing) {
                return Err(self.not_asked(&name, *p, erased::spelled(need)));
            }
            needs.extend(has);
        }
        for (name, has, of) in self.containers(signature.inputs()) {
            let missing: Needs =
                needs.iter().filter(|n| of.contains(&n.0) && !has.contains(n)).copied().collect();
            if let Some((p, _)) = missing.first() {
                let bounds = missing.iter().filter(|(q, need)| {
                    // `Ord` says that already.
                    q == p && (*need != "eq" || !missing.contains(&(*p, "ord")))
                });
                let bounds = bounds.map(|(_, need)| erased::spelled(need)).collect::<Vec<_>>().join(" + ");
                return Err(self.not_asked(&name, *p, &bounds));
            }
            needs.extend(has);
        }
        if let Some((p, _)) = needs.iter().find(|(_, need)| *need == "read") {
            if self.scope.len() > erased::MOST_READ {
                return Err(format!("it has more than {} type parameters", erased::MOST_READ));
            }
            let types = signature.inputs().iter().chain([&output]);
            if let Some((ty, by)) = types.filter_map(|ty| Some((*ty, self.hides(*ty)?))).next() {
                return Err(format!(
                    "it can make values of the type `{}` and has the type `{ty}` in its signature, which holds a \
                     `{by}`. That could keep the code that makes them, and nobody would know for which type of Blood: \
                     give the result a type of its own",
                    self.scope[*p]
                ));
            }
        }
        Ok(erased::named(&self.scope, &needs))
    }

    fn not_asked(&self, name: &str, p: usize, bounds: &str) -> String {
        let parameter = self.scope[p];
        format!(
            "it needs `{parameter}: {bounds}`, and `{name}` does not ask that of its values. Write \
             `pub type {name}<{parameter}: {bounds}>` if it should"
        )
    }

    /// The part of the type in which Rust could keep a function for one type of Blood where the type itself does not
    /// say so: any trait object that need not live forever, and any pointer to a function. One that lives forever is
    /// about no type parameter, because [`erased::needs`] allows none with `T: 'static`.
    fn hides(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let mut parameter = ty.peel_refs();
        while let Some(held) = parameter.boxed_ty() {
            parameter = held.peel_refs();
        }
        // The caller gave that, and nobody can put another one there.
        if parameter.is_trait() && !matches!(ty.kind(), ty::Ref(_, _, Mutability::Mut)) {
            return None;
        }
        self.found_in(ty, &mut HashSet::new())
    }

    fn found_in(&self, ty: Ty<'tcx>, seen: &mut HashSet<Ty<'tcx>>) -> Option<Ty<'tcx>> {
        // A type whose fields never come to an end can hold anything.
        if seen.len() > MOST_SEEN {
            return Some(ty);
        }
        if !seen.insert(ty) {
            return None;
        }
        match ty.kind() {
            ty::Dynamic(_, lives) => (!lives.is_static()).then_some(ty),
            // Of an alias that stays one nobody knows what it holds.
            ty::FnPtr(..) | ty::Alias(..) => Some(ty),
            // The arguments as well as the fields: a `Vec` has an address of bytes, and says of what in passing.
            ty::Adt(adt, args) => args.types().find_map(|of| self.found_in(of, seen)).or_else(|| {
                adt.all_fields().find_map(|field| {
                    self.found_in(generic::normalized(self.tcx, adt.did(), field.ty(self.tcx, args)), seen)
                })
            }),
            ty::Ref(_, of, _) | ty::RawPtr(of, _) | ty::Slice(of) | ty::Array(of, _) => {
                self.found_in(*of, seen)
            }
            ty::Tuple(parts) => parts.iter().find_map(|part| self.found_in(part, seen)),
            _ => None,
        }
    }

    /// The generic types in `types`: the name of each, what its values have, and its parameters.
    fn containers(&self, types: &[Ty<'tcx>]) -> Vec<(String, Needs, Vec<usize>)> {
        let parts = types.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
        let found = parts.filter_map(|ty| self.exposed_with(ty)).filter(|(_, of)| !of.is_empty());
        found
            .map(|(t, of)| {
                let has = self.elements.get(&t.name).cloned().unwrap_or_default();
                (t.name.to_string(), has.into_iter().map(|(p, need)| (of[p], need)).collect(), of)
            })
            .collect()
    }
}
