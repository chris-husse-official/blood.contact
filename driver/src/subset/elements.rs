//! What a generic type and each function that has one in its signature ask of the values that Blood puts there.
//!
//! A value brings along what it can do when it goes into Rust, and it is the container that says what this is. So a
//! function that needs more of the values than one of its containers asks for cannot cross.

use super::closures::Bounds;
use super::{Collector, leads};
use crate::erased::{self, Needs, Parameter};
use crate::marks::{ExposedType, Methods};
use crate::traits::Method;
use rustc_middle::ty::{FnSig, Ty};
use std::collections::{BTreeMap, BTreeSet};

/// What no value has to have that is there already: every one brings `clone`, and a default comes from nothing.
const NOT_OF_A_VALUE: [&str; 2] = [erased::BROUGHT, "default"];

/// What `missing` has for `p`, as bounds in Rust.
fn spelled(missing: &Needs, p: usize) -> String {
    // `Ord` says `Eq` already.
    let is_said = |need: &str| missing.iter().any(|(q, other)| *q == p && erased::implied(other).contains(&need));
    let needs = missing.iter().filter(|(q, need)| *q == p && !is_said(need));
    needs.map(|(_, need)| erased::spelled(need)).collect::<Vec<_>>().join(" + ")
}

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
        let own = own.filter_map(|method| Some((method, method.name(), self.arguments(t, method.def_id)?)));
        let of_traits = self.methods_of_traits(t).into_iter().map(|some| (some.method, some.name, some.args));
        for (method, name, args) in own.chain(of_traits) {
            let Ok(args) = args else { continue };
            let Ok(needs) = erased::needs_of(tcx, method.def_id, args) else { continue };
            if let Methods::Listed(names) = &t.methods {
                if names.iter().any(|n| n.name == name) {
                    all.extend(needs.into_iter().filter(|(p, _)| *p < t.elements.len()));
                }
                continue;
            }
            let signature = tcx.fn_sig(method.def_id).instantiate(tcx, args).skip_binder();
            // A parameter of the method itself has a number after those of the type.
            let taken = erased::taken(tcx, signature.inputs()).into_iter().filter(|p| *p < t.elements.len());
            for p in taken {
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
        let own = needs.clone();
        // A value may go from any of them into any other, so each is held against what all of them ask for together.
        let of_containers: Needs =
            results.iter().chain(&inputs).flat_map(|(_, has, _)| has.iter().copied()).collect();
        needs.extend(&of_containers);
        for (name, has, of) in &results {
            // What the type can make a value with stays in it, and only what asks for the same may touch it then. A
            // default needs nothing that could stay: `makers.rs` finds code that does.
            let is_missing = |n: &&(usize, _)| n.1 == "read" && of.contains(&n.0) && !has.contains(*n);
            if let Some((p, need)) = needs.iter().find(is_missing) {
                return Err(self.not_asked(name, *p, erased::spelled(need)));
            }
        }
        // A value that gets into a result later can get from there into all that it shares with the others. Nobody asks it
        // then for more than the result does.
        for (name, of, ty) in self.places(&[output]) {
            let holds = leads::holds(tcx, ty);
            let has: Needs =
                self.elements.get(&name).into_iter().flatten().map(|(i, need)| (of[*i], *need)).collect();
            let takes =
                |p: usize| of.iter().enumerate().any(|(i, q)| *q == p && self.takers.contains(&(name, i)));
            let is_missing = |n: &&(usize, _)| {
                let is_asked = holds.code && own.contains(*n) || holds.shares && of_containers.contains(*n);
                is_asked && takes(n.0) && !has.contains(*n) && !NOT_OF_A_VALUE.contains(&n.1)
            };
            let missing: Needs = needs.iter().filter(is_missing).copied().collect();
            if let Some((p, _)) = missing.first() {
                return Err(self.not_asked(name.as_str(), *p, &spelled(&missing, *p)));
            }
        }
        for (name, has, of) in &inputs {
            // A value that Rust makes does not come from one that is there.
            let is_missing =
                |n: &&(usize, _)| of.contains(&n.0) && !has.contains(*n) && !NOT_OF_A_VALUE.contains(&n.1);
            let missing: Needs = needs.iter().filter(is_missing).copied().collect();
            if let Some((p, _)) = missing.first() {
                return Err(self.not_asked(name, *p, &spelled(&missing, *p)));
            }
        }
        if needs.iter().any(|(_, need)| erased::MADE.contains(need)) && self.scope.len() > erased::MOST_MADE {
            return Err(format!("it has more than {} type parameters", erased::MOST_MADE));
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
