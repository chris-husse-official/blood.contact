//! Finds the types that functions give and that have no name, before anything is described: see [`crate::given`].

use super::function::{Asked, Called};
use super::{Collector, callable, constant};
use crate::erased;
use crate::given::{self, Added, Writer, name_for};
use crate::kinds::object::boxed::is_iterator;
use crate::marks::{self, ExposedType, Methods};
use crate::traits::{self, Method};
use rustc_middle::ty::{self, Region, Ty, TyCtxt};
use rustc_span::Symbol;

impl<'tcx> Collector<'_, 'tcx> {
    /// The types in `given`, and those that are missing there. `None`: none is.
    pub(super) fn without_a_name(&mut self, given: &Added, bare: &[ExposedType]) -> Option<Added> {
        self.given.replace(given.clone());
        self.name_what_leads_to(bare);
        for t in self.types {
            self.scope = t.elements.clone();
            for some in self.offered(t, &[]) {
                let Ok(args) = some.args else { continue };
                if !is_wanted(self.tcx, t, some.method.def_id, some.name)
                    || self.asks_serde(some.method.def_id)
                {
                    continue;
                }
                let own = erased::new_parameters(self.tcx, some.method.def_id, args, &t.elements);
                self.scope.extend(own);
                self.look_at(
                    (some.method.def_id, args),
                    Some(t),
                    Called::Method { name: some.name, of: some.of },
                );
                self.scope.truncate(t.elements.len());
            }
            let tcx = self.tcx;
            for (of, method) in traits::METHODS.iter().filter_map(|m| Some((m, m.find(tcx, t)?.ok()?))) {
                if is_wanted(self.tcx, t, method.0, Symbol::intern(of.name)) {
                    self.look_at(method, Some(t), Called::ByTrait(of));
                }
            }
        }
        for f in self.functions {
            if let Ok(method) = self.free_arguments(f) {
                self.look_at(method, None, Called::Free(f));
            }
        }
        // The second pass over the methods says this again.
        self.skipped.clear();
        self.find_ways();
        self.is_given_more.take().then(|| self.given.take())
    }

    /// Gives a name to the borrows and the box of each type without a size, unless the crate has: `Slice.Ref`, `Slice.Mut` and
    /// `Slice.Box`.
    fn name_what_leads_to(&mut self, bare: &[ExposedType]) {
        let tcx = self.tcx;
        for (i, t) in bare.iter().enumerate() {
            let ty = t.ty(tcx);
            let is_other = |other: &&ExposedType| other.name == t.name || self.erased(other.ty(tcx)) == self.erased(ty);
            if let Some(other) = self.types.iter().filter(|other| other.name == t.name).chain(bare[..i].iter().filter(is_other)).next() {
                let message = format!("is there already, as `{}`", tcx.def_path_str(other.named()));
                self.error(t.span, t.name.as_str(), &message);
                continue;
            }
            let needs = match erased::written(tcx, t) {
                Ok(needs) => needs,
                Err(why) => {
                    self.error(t.span, t.name.as_str(), &why);
                    continue;
                }
            };
            self.scope = t.elements.clone();
            // One that none of the type's own is.
            let index = tcx.generics_of(t.named()).count() as u32;
            let lent = Region::new_early_param(tcx, ty::EarlyParamRegion { index, name: Symbol::intern("'lent") });
            let own = crate::borrows::lifetimes(tcx, ty).into_iter().filter(|lifetime| !lifetime.is_static());
            let own: Vec<_> = own.collect();
            let borrowed: Vec<_> = [lent].into_iter().chain(own.iter().copied()).collect();
            for (name, ty, lifetimes) in [
                ("Ref", Ty::new_imm_ref(tcx, lent, ty), &borrowed),
                ("Mut", Ty::new_mut_ref(tcx, lent, ty), &borrowed),
                ("Box", Ty::new_box(tcx, ty), &own),
            ] {
                if self.exposed_as(ty).is_none_or(|t| t.is_given) {
                    self.give(format!("{}.{name}", t.name), ty, lifetimes.clone(), needs.clone());
                }
            }
        }
    }

    fn look_at(&mut self, (item, args): Method<'tcx>, owner: Option<&ExposedType>, called: Called<'_>) {
        let tcx = self.tcx;
        if callable::check_stable(tcx, item).is_err() || constant::is_one(tcx, item) {
            return;
        }
        let asked = Asked::new(item, args, owner, called);
        let Ok(closures) = self.closure_bounds(item, args) else { return };
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args));
        let Ok((signature, _)) = self.receiver(&asked, signature) else { return };
        self.name_trait_objects(item, self.with_one_borrow(item, signature).0, &closures);
        // This notes a box that is missing.
        if self.boxed(&asked, signature, &closures).is_err() {
            return;
        }
        let has_futures = tcx.lang_items().future_trait().is_some();
        let output = has_futures.then(|| self.future_output(item, signature.output())).flatten();
        let output = output.unwrap_or(signature.output());
        for value in self.parts_of_result(output) {
            self.name_place(value);
            let value = self.with_boxed_closures(&asked, value).unwrap_or(value);
            if self.is_iterator_without_a_name(value) {
                self.give_name(&asked, value);
            }
        }
    }

    /// Whether it is a generic iterator, as `Rev<Iter<'a, T>>`, that no `pub type` stands for.
    fn is_iterator_without_a_name(&self, ty: Ty<'tcx>) -> bool {
        let ty::Adt(adt, args) = *ty.kind() else { return false };
        // A range is a value with two ends, which `next` changes only by the way.
        let is_range = self.tcx.lang_items().iter().any(|(_, item)| item == adt.did());
        !is_range
            && args.non_erasable_generics().next().is_some()
            && self.exposed_as(ty).is_none_or(|t| t.is_given)
            && self.data_type(ty).is_err()
            && self.is_nameable(adt)
            && is_iterator(self.tcx, ty)
    }

    /// Notes that `ty`, which the function gives, needs a name.
    pub fn give_name(&self, asked: &Asked<'_, 'tcx>, ty: Ty<'tcx>) {
        let mut lifetimes = crate::borrows::lifetimes(self.tcx, ty);
        lifetimes.retain(|lifetime| !lifetime.is_static() && !lifetime.is_bound());
        let is_taken = |name: &str| {
            let is_variant = |owner: &ExposedType| {
                let adt = self.tcx.type_of(owner.item).skip_binder().ty_adt_def();
                let (_, last) = name.split_once('.').unwrap_or_default();
                adt.is_some_and(|adt| adt.variants().iter().any(|variant| variant.name.as_str() == last))
            };
            self.types.iter().any(|t| t.name.as_str() == name)
                || asked.owner.is_some_and(is_variant)
                || self.given.borrow().has(name)
        };
        let name = name_for(asked.owner.map(|owner| owner.name), asked.name(), is_taken);
        // A closure can have what the function asks of its values, and needs it of those that it gets.
        let needs = if self.is_closure_of_values(ty.boxed_ty().unwrap_or(ty)) {
            let needs = erased::needs_of(self.tcx, asked.item, asked.args).unwrap_or_default();
            needs
                .into_iter()
                .filter(|(_, need)| *need != erased::BROUGHT && !erased::is_made_by(need))
                .collect()
        } else {
            Default::default()
        };
        self.give(name, ty, lifetimes, needs);
    }

    /// Notes that `ty` is called `name`, and its values have what `needs` says.
    pub fn give(&self, name: String, ty: Ty<'tcx>, lifetimes: Vec<Region<'tcx>>, needs: erased::Needs) {
        let mut own = Vec::new();
        lifetimes.into_iter().for_each(|lifetime| {
            if !own.contains(&lifetime) {
                own.push(lifetime);
            }
        });
        let new = Writer::new(self, own, &self.scope).item(ty, name, needs);
        if new.is_some_and(|new| given::add(&mut self.given.borrow_mut().types, new)) {
            self.is_given_more.set(true);
        }
    }
}

/// Whether Blood gets the method, if it can cross.
fn is_wanted(tcx: TyCtxt<'_>, t: &ExposedType, method: rustc_hir::def_id::DefId, name: Symbol) -> bool {
    match &t.methods {
        Methods::None => false,
        Methods::Listed(names) => names.iter().any(|n| n.name == name),
        Methods::All => !marks::is_marked(tcx, method, "skip"),
        Methods::Possible | Methods::Beside(_) => {
            t.methods.named(name.as_str()).is_some() || super::methods::why_to_be_named(tcx, method).is_none()
        }
    }
}
