//! What a generic type and each function that has one in its signature ask of the values that Blood puts there.
//!
//! A value brings along what it can do when it goes into Rust, and it is the container that says what this is. So a
//! function that needs more of the values than one of its containers asks for cannot cross.

use super::{Collector, NOT_FILLED};
use crate::erased::{self, Needs, Parameter};
use crate::generic;
use crate::marks::{ExposedType, Methods};
use crate::traits::Method;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{FnSig, GenericArgsRef, Ty};
use std::collections::{BTreeMap, BTreeSet};

impl<'tcx> Collector<'_, 'tcx> {
    /// Settles what the values in the type have: what the `pub type` says, what every method needs that is listed by
    /// name, and what no method can do without that takes such a value.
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
        // `insert` needs `K: Hash + Eq`, and `insert_sorted` needs `K: Ord`, too: that is more than a table does.
        let mut least: BTreeMap<usize, BTreeSet<&'static str>> = BTreeMap::new();
        let items = tcx.inherent_impls(t.item).iter();
        for method in items.flat_map(|i| tcx.associated_items(*i).in_definition_order()) {
            if !method.is_fn() || !tcx.visibility(method.def_id).is_public() {
                continue;
            }
            let Some(Ok(args)) = self.arguments(t, method.def_id) else { continue };
            let Ok(needs) = erased::needs_of(tcx, method.def_id, args) else { continue };
            if let Methods::Listed(names) = &t.methods {
                if names.iter().any(|n| n.name == method.name()) {
                    all.extend(needs.into_iter().filter(|(p, _)| *p < t.elements.len()));
                }
                continue;
            }
            let signature = tcx.fn_sig(method.def_id).instantiate(tcx, args).skip_binder();
            for p in erased::taken(tcx, signature.inputs()) {
                let of: BTreeSet<_> = needs.iter().filter(|n| n.0 == p).map(|n| n.1).collect();
                least.entry(p).and_modify(|least| least.retain(|need| of.contains(need))).or_insert(of);
            }
        }
        all.extend(least.into_iter().flat_map(|(p, of)| of.into_iter().map(move |need| (p, need))));
        self.elements.insert(t.name, all);
    }

    /// What `method` calls its parameters and those of its `impl`: see [`generic::arguments`]. One of its own is a new
    /// parameter for Blood if it can be, and else one of the type's, like the type of the key that `get` looks for.
    pub(super) fn arguments(
        &self,
        t: &ExposedType,
        method: DefId,
    ) -> Option<Result<GenericArgsRef<'tcx>, String>> {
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
        for (_, has, _) in self.containers(&[signature.output()]) {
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
                let parameter = self.scope[*p];
                return Err(format!(
                    "it needs `{parameter}: {bounds}`, and `{name}` does not ask that of its values. Write \
                     `pub type {name}<{parameter}: {bounds}>` if it should"
                ));
            }
            needs.extend(has);
        }
        Ok(erased::named(&self.scope, &needs))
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
