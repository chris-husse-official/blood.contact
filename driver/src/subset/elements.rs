//! What a generic type and each function that has one in its signature ask of the values that Blood puts there.
//!
//! A value brings along what it can do when it goes into Rust, and it is the container that says what this is. So a
//! function that needs more of the values than one of its containers asks for cannot cross.

use super::Collector;
use super::closures::Bounds;
use crate::erased::{self, Needs, Parameter};
use crate::generic;
use crate::marks::{ExposedType, Methods};
use crate::traits::Method;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClauseKind, FnSig, GenericArgsRef, Ty};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// How many types one may be made of.
const MOST_SEEN: usize = 1000;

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
        let items = items.flat_map(|i| tcx.associated_items(*i).in_definition_order());
        let own = items.filter(|method| method.is_fn() && tcx.visibility(method.def_id).is_public());
        let own = own.filter_map(|method| Some((method, self.arguments(t, method.def_id)?)));
        for (method, args) in own.chain(self.methods_of_traits(t)) {
            let Ok(args) = args else { continue };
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

    /// The type parameters of a function that Blood calls with `args`, with what each needs.
    pub(super) fn elements_of(
        &self,
        (item, args): Method<'tcx>,
        is_of_trait: bool,
        signature: FnSig<'tcx>,
        closures: &Bounds<'tcx>,
    ) -> Result<Vec<Parameter>, String> {
        let tcx = self.tcx;
        if self.scope.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(twice) = (1..self.scope.len()).find(|p| self.scope[..*p].contains(&self.scope[*p])) {
            return Err(format!(
                "it has a type parameter `{}` of its own, and so has its type: call that one differently in the `pub type`",
                self.scope[twice]
            ));
        }
        // A method of a trait has no more bounds than its `impl`, except on parameters that the wrapper gives.
        let mut needs = erased::needs_of(tcx, if is_of_trait { tcx.parent(item) } else { item }, args)?;
        let future_gives = self.future_output(item, signature.output());
        let output = future_gives.unwrap_or(signature.output());
        let results = self.containers(&[output]);
        // One that Rust passes to a closure has values that Blood has put there, or Blood puts some there now.
        let inputs: Vec<_> = signature.inputs().iter().copied().chain(closures.types()).collect();
        let inputs = self.containers(&inputs);
        // A value may go from any of them into any other, so each is held against what all of them ask for together.
        needs.extend(results.iter().chain(&inputs).flat_map(|(_, has, _)| has.iter().copied()));
        for (name, has, of) in &results {
            // What the type can make a value with stays in it, and only what asks for the same may touch it then. A
            // default needs nothing that could stay, except for what `hides` finds.
            let is_missing = |n: &&(usize, _)| n.1 == "read" && of.contains(&n.0) && !has.contains(*n);
            if let Some((p, need)) = needs.iter().find(is_missing) {
                return Err(self.not_asked(name, *p, erased::spelled(need)));
            }
        }
        for (name, has, of) in &inputs {
            // A value that Rust makes does not come from one that is there.
            let is_missing = |n: &&(usize, _)| {
                of.contains(&n.0) && !has.contains(*n) && ![erased::BROUGHT, "default"].contains(&n.1)
            };
            let missing: Needs = needs.iter().filter(is_missing).copied().collect();
            if let Some((p, _)) = missing.first() {
                let bounds = missing.iter().filter(|(q, need)| {
                    // `Ord` says that already.
                    q == p && (*need != "eq" || !missing.contains(&(*p, "ord")))
                });
                let bounds = bounds.map(|(_, need)| erased::spelled(need)).collect::<Vec<_>>().join(" + ");
                return Err(self.not_asked(name, *p, &bounds));
            }
        }
        if let Some((p, _)) = needs.iter().find(|(_, need)| erased::MADE.contains(need)) {
            if self.scope.len() > erased::MOST_MADE {
                return Err(format!("it has more than {} type parameters", erased::MOST_MADE));
            }
            let types = || signature.inputs().iter().chain([&output]);
            let forever = self.can_live_forever(item, args) || types().any(|ty| self.asks_forever(*ty));
            if let Some((ty, by)) = types().filter_map(|ty| Some((*ty, self.hides(*ty, forever)?))).next() {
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
    /// say so: any trait object, and any pointer to a function. If no type parameter can live `forever`, a trait object
    /// that does is about none.
    fn hides(&self, ty: Ty<'tcx>, forever: bool) -> Option<Ty<'tcx>> {
        // One that the caller gives for the call, and nobody can put another one there.
        if ty.boxed_ty().unwrap_or(ty).peel_refs().is_trait() {
            return None;
        }
        self.found_in(ty, forever, &mut HashSet::new())
    }

    /// Whether `item` has a bound such as `T: 'static`.
    fn can_live_forever(&self, item: DefId, args: GenericArgsRef<'tcx>) -> bool {
        let bounds = self.tcx.predicates_of(item).instantiate(self.tcx, args).predicates;
        bounds.iter().any(|bound| match bound.kind().skip_binder() {
            ClauseKind::TypeOutlives(of) => of.1.is_static(),
            _ => false,
        })
    }

    /// Whether a type in `ty` has such a bound: for a function that names the type it holds, too.
    fn asks_forever(&self, ty: Ty<'tcx>) -> bool {
        ty.walk().filter_map(|part| part.as_type()).any(|ty| match ty.kind() {
            ty::Adt(adt, args) => self.can_live_forever(adt.did(), args),
            _ => false,
        })
    }

    fn found_in(&self, ty: Ty<'tcx>, forever: bool, seen: &mut HashSet<Ty<'tcx>>) -> Option<Ty<'tcx>> {
        // A type whose fields never come to an end can hold anything.
        if seen.len() > MOST_SEEN {
            return Some(ty);
        }
        // The value of Blood itself brings its own function.
        if !seen.insert(ty) || erased::parameter(self.tcx, ty).is_some() {
            return None;
        }
        match ty.kind() {
            ty::Dynamic(_, lives) => (forever || !lives.is_static()).then_some(ty),
            // Of an alias that stays one nobody knows what it holds.
            ty::FnPtr(..) | ty::Alias(..) => Some(ty),
            // The arguments as well as the fields: a `Vec` has an address of bytes, and says of what in passing.
            ty::Adt(adt, args) => {
                args.types().find_map(|of| self.found_in(of, forever, seen)).or_else(|| {
                    adt.all_fields().find_map(|field| {
                        self.found_in(
                            generic::normalized(self.tcx, adt.did(), field.ty(self.tcx, args)),
                            forever,
                            seen,
                        )
                    })
                })
            }
            ty::Ref(_, of, _) | ty::RawPtr(of, _) | ty::Slice(of) | ty::Array(of, _) => {
                self.found_in(*of, forever, seen)
            }
            ty::Tuple(parts) => parts.iter().find_map(|part| self.found_in(part, forever, seen)),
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
