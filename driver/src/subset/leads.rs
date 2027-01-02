//! Which generic types a value of Blood's can get into, or through which into another one.
//!
//! A value has what the function asks that puts it in. An `Entry` of a map puts values into the map, so it has to ask for
//! what the functions of the map need. An iterator over the same map puts none there, and may ask for nothing.

use super::{Collector, constant};
use crate::given;
use crate::erased;
use crate::generic;
use crate::marks::{self, ExposedType, Methods};
use crate::traits::{self, Method, TraitMethod};
use rustc_hir::LangItem;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Symbol, sym};
use std::collections::{BTreeSet, HashSet};

/// The name of a generic type, and the number of one of its parameters.
type Place = (Symbol, usize);

/// One function: for each type parameter, the types it takes that have it, and what would let a value into those.
struct Way {
    into: Vec<Place>,
    from: Vec<Place>,
    is_open: bool,
}

/// What a type holds besides its own values.
#[derive(Clone, Copy, Default)]
pub(super) struct Holds {
    /// Something that others can have, too: a borrow, a pointer, or what nobody can look into.
    pub shares: bool,
    /// A function that can have come from one with other bounds.
    pub code: bool,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Finds all types that can take a value of Blood's, for [`Self::elements_of`].
    pub(super) fn find_takers(&mut self) {
        // And without them, a crate may have no `std` to look for.
        if self.types.iter().all(|t| t.elements.is_empty()) {
            return;
        }
        let mut ways = Vec::new();
        for t in self.types.iter().filter(|t| !t.elements.is_empty()) {
            self.takers.extend(self.taken_by_closure(t).into_iter().map(|i| (t.name, i)));
            self.methods_to_look_at(t).into_iter().for_each(|(method, of)| self.ways(method, of, &mut ways));
            // What has a field that Blood can change takes any value, and so does what is in the field.
            let fields = self.open_field_types(t);
            if !fields.is_empty() {
                let own = (0..t.elements.len()).map(|i| (t.name, i));
                let inside = self.places(&fields);
                let inside = inside.iter().flat_map(|(name, of, _)| (0..of.len()).map(|i| (*name, i)));
                ways.push(Way { into: own.chain(inside).collect(), from: Vec::new(), is_open: true });
            }
        }
        for f in self.functions {
            let choice = self.choice_of(f);
            if constant::is_one(self.tcx, f.item) || choice.is_empty() && self.asks_serde(f.item) {
                continue;
            }
            if let Ok(args) = self.function_arguments(f.item, &choice) {
                self.ways((f.item, args), None, &mut ways);
            }
        }
        loop {
            let count = self.takers.len();
            for way in &ways {
                if way.is_open || way.from.iter().any(|place| self.takers.contains(place)) {
                    self.takers.extend(way.into.iter().copied());
                }
            }
            if self.takers.len() == count {
                return;
            }
        }
    }

    /// The parameters of `t` whose values it gets when it is called, if it is a closure.
    fn taken_by_closure(&self, t: &ExposedType) -> BTreeSet<usize> {
        let held = self.held(t.ty(self.tcx)).and_then(|held| held.principal());
        let held = held.filter(|of| self.tcx.fn_trait_kind_from_def_id(of.def_id()).is_some());
        held.map_or_else(BTreeSet::new, |of| erased::new_in(self.tcx, of.skip_binder().args.type_at(0), 0))
    }

    /// The methods that Blood may get, more rather than fewer.
    fn methods_to_look_at(&self, t: &ExposedType) -> Vec<(Method<'tcx>, Option<&'static TraitMethod>)> {
        let tcx = self.tcx;
        let is_wanted = |name: &str| match &t.methods {
            Methods::Listed(names) => names.iter().any(|n| n.as_str() == name),
            Methods::None => false,
            Methods::All | Methods::Possible | Methods::Beside(_) => true,
        };
        let own = self.own_methods(t).into_iter().map(|m| (m.method.def_id, m.args, m.method.name()));
        let own = own.filter(|(m, ..)| !marks::is_marked(tcx, *m, "skip"));
        let of_traits = self.methods_of_traits(t).into_iter().map(|m| (m.method.def_id, m.args, m.name));
        let named = own.chain(of_traits).filter(|(m, _, name)| is_wanted(name.as_str()) || given::is_way(tcx, *m));
        let named = named.filter(|(m, ..)| !constant::is_one(tcx, *m));
        let named = named.filter_map(|(m, args, _)| Some(((m, args.ok()?), None)));
        let named = named.filter(|((m, args), _): &(Method<'tcx>, _)| !self.has_serde_values(*m, args));
        let of_std = traits::METHODS.iter().filter(|m| is_wanted(m.name));
        let of_std = of_std.filter_map(|m| Some((m.find(tcx, t)?.ok()?, Some(m))));
        named.chain(of_std).collect()
    }

    fn ways(&self, (item, args): Method<'tcx>, of_trait: Option<&TraitMethod>, ways: &mut Vec<Way>) {
        let tcx = self.tcx;
        let Ok(closures) = self.closure_bounds(item, args) else { return };
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args));
        let signature = of_trait.map_or(signature, |m| m.signature(tcx, signature));
        let signature = generic::normalized(tcx, item, signature);
        let output = self.future_output(item, signature.output()).unwrap_or(signature.output());
        let inputs: Vec<_> = signature.inputs().iter().copied().chain(closures.types()).collect();
        let inputs = self.places(&inputs);
        // One that holds nothing of the others leads to none of them.
        let results = self.places(&[output]).into_iter().filter(|(_, _, ty)| holds(tcx, *ty).shares);
        let all: Vec<_> = inputs.iter().cloned().chain(results).collect();
        let needs = erased::needs_of(tcx, item, args);
        let is_cloned = |p| {
            needs.as_ref().map_or(true, |all| ["clone", "copy"].iter().any(|need| all.contains(&(p, *need))))
        };
        let values = signature.inputs().iter().copied();
        let values = values.filter(|ty| looked_at(tcx, *ty, signature).is_none_or(is_cloned));
        let values: Vec<_> = values.chain(closures.results()).collect();
        let mut open = self.values_in(&values);
        // Rust makes one that has what this function asks.
        if let Ok(needs) = &needs {
            open.extend(needs.iter().filter(|(_, need)| erased::is_made_by(need)).map(|(p, _)| *p));
        }
        let of = |all: &[(Symbol, Vec<usize>, Ty<'tcx>)], p: usize| -> Vec<Place> {
            let places =
                all.iter().flat_map(|(name, of, _)| of.iter().enumerate().map(|(i, q)| (*name, i, *q)));
            places.filter(|(_, _, q)| *q == p).map(|(name, i, _)| (name, i)).collect()
        };
        let parameters: BTreeSet<usize> = inputs.iter().flat_map(|(_, of, _)| of.iter().copied()).collect();
        ways.extend(parameters.into_iter().map(|p| Way {
            into: of(&inputs, p),
            from: of(&all, p),
            is_open: open.contains(&p),
        }));
    }

    /// The generic types in `types`, with the parameters that stand for theirs.
    pub(super) fn places(&self, types: &[Ty<'tcx>]) -> Vec<(Symbol, Vec<usize>, Ty<'tcx>)> {
        let parts = types.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
        parts.filter_map(|ty| self.container(ty).map(|(t, of)| (t.name, of, ty))).collect()
    }

    /// The generic type that `ty` is, with the parameters that stand for its own, if it stays in Rust. Of one that is data,
    /// Blood has the parts: a value in it is as good as one alone.
    pub fn container(&self, ty: Ty<'tcx>) -> Option<(&ExposedType, Vec<usize>)> {
        self.exposed_with(ty).filter(|(t, of)| !of.is_empty() && !self.open_data.contains(&t.name))
    }

    /// Finds the generic types that are data. A list of one that is not yet found is none, so one with a list of itself is never
    /// found.
    pub(super) fn find_open_data(&mut self) {
        loop {
            let count = self.open_data.len();
            for t in self.types.iter().filter(|t| !t.elements.is_empty()) {
                self.scope = t.elements.clone();
                if self.plain(t.ty(self.tcx)).is_some() {
                    self.open_data.insert(t.name);
                }
            }
            if self.open_data.len() == count {
                return;
            }
        }
    }

    /// The parameters of which there is a value in `types` outside of every generic type.
    fn values_in(&self, types: &[Ty<'tcx>]) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        for ty in types {
            let mut parts = ty.walk();
            while let Some(part) = parts.next() {
                let Some(ty) = part.as_type() else { continue };
                if self.container(ty).is_some() {
                    parts.skip_current_subtree();
                } else if let Some(p) = erased::parameter(self.tcx, ty) {
                    found.insert(p);
                    parts.skip_current_subtree();
                }
            }
        }
        found
    }
}

/// The parameter of which `ty` is a borrow that ends with the call, as the key that a map looks for: nothing can keep that,
/// but a copy of it.
fn looked_at<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, signature: ty::FnSig<'tcx>) -> Option<usize> {
    let ty::Ref(lifetime, to, ty::Mutability::Not) = *ty.kind() else { return None };
    let mut count = 0;
    tcx.for_each_free_region(&signature, |r| count += usize::from(r == lifetime));
    let is_free = matches!(lifetime.kind(), ty::ReLateParam(_)) && count == 1;
    is_free.then(|| erased::parameter(tcx, to)).flatten()
}

pub(super) fn holds<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Holds {
    let mut found = Holds::default();
    look_into(tcx, ty, &mut HashSet::new(), &mut found);
    found
}

fn look_into<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, seen: &mut HashSet<Ty<'tcx>>, found: &mut Holds) {
    // A type without an end, `struct Deep<T>(Option<Box<Deep<(T, T)>>>)`.
    const MOST: usize = 1000;
    if seen.len() > MOST {
        *found = Holds { shares: true, code: true };
    }
    if (found.shares && found.code) || erased::is_value(tcx, ty) || !seen.insert(ty) {
        return;
    }
    let mut into = |ty| look_into(tcx, ty, seen, found);
    match *ty.kind() {
        ty::Adt(adt, _) if adt.is_phantom_data() => {}
        ty::Adt(adt, args) if owns_alone(tcx, adt) => args.types().for_each(into),
        ty::Adt(adt, args) => {
            let env = generic::without_bounds(tcx);
            adt.all_fields().for_each(|field| {
                let ty = field.ty(tcx, args);
                into(tcx.try_normalize_erasing_regions(env, ty).unwrap_or(ty));
            });
        }
        ty::Tuple(parts) => parts.iter().for_each(into),
        ty::Array(of, _) | ty::Slice(of) => into(of),
        ty::Ref(_, to, _) | ty::RawPtr(to, _) => {
            into(to);
            found.shares = true;
        }
        ty::FnPtr(..) => found.code = true,
        _ if ty.is_primitive() || ty.is_str() || ty.is_never() => {}
        // A `dyn Trait`, a closure, and whatever else has no fields to look at.
        _ => *found = Holds { shares: true, code: true },
    }
}

/// The containers of the standard library that have pointers in them to what is theirs alone.
fn owns_alone(tcx: TyCtxt<'_>, adt: ty::AdtDef<'_>) -> bool {
    let named = [
        sym::Vec,
        sym::VecDeque,
        sym::LinkedList,
        sym::BinaryHeap,
        sym::HashMap,
        sym::HashSet,
        sym::BTreeMap,
        sym::BTreeSet,
    ];
    let did = adt.did();
    adt.is_box()
        || tcx.is_lang_item(did, LangItem::String)
        || named.iter().any(|name| tcx.is_diagnostic_item(*name, did))
}
