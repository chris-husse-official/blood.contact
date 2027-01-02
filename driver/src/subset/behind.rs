//! The methods of what a type derefs to, as `get` of a list with `Deref<Target = [T]>`. Blood gets those that the mark asks for, as
//! methods of the type itself: it lends the whole value for the call, and the wrapper goes to what is behind it.

use super::chosen::Choice;
use super::instances::{Of, Offered};
use super::Collector;
use crate::reasons;
use crate::erased;
use crate::generic;
use crate::marks::{ExposedType, Methods, With};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::fast_reject::{TreatParams, simplify_type};
use rustc_middle::ty::{self, FnSig, GenericArgsRef, Ty, TypeVisitableExt};
use rustc_span::Symbol;
use std::collections::BTreeSet;

/// What stands in front of a `self` to get to what is that many times behind it, without the `mut`.
const TO: [(&str, &str); 3] = [("&**", "&mut **"), ("&***", "&mut ***"), ("&****", "&mut ****")];

impl<'tcx> Collector<'_, 'tcx> {
    /// The methods that the mark lists or picks types for, if neither the type nor a trait that the mark names has them. Each is of
    /// the nearest type behind it that has one with the name.
    pub(super) fn methods_behind(&self, t: &ExposedType) -> Vec<Offered<'tcx>> {
        let (tcx, mut found) = (self.tcx, Vec::new());
        let listed = t.methods.names();
        let asked: BTreeSet<Symbol> = listed.iter().chain(t.with.iter().map(|with| &with.method)).map(|name| name.name).collect();
        if t.pointer.is_some() {
            return found;
        }
        for name in asked.into_iter().filter(|name| !self.is_in_front(t, *name)) {
            let with: Vec<&With> = t.with.iter().filter(|with| with.method.name == name).collect();
            for levels in 1..=TO.len() {
                let Some(behind) = self.derefs_to(t, t.named(), levels) else { break };
                let methods = self.methods_named(behind, name);
                let of = Of { by: "", behind: levels, other: None };
                for method in &methods {
                    let mut add = |choice: &Choice<'tcx>, name| {
                        let args = self.arguments_behind(t, method.def_id, levels, choice);
                        found.extend(args.map(|args| Offered { method, args, name, of, impls: Vec::new() }));
                    };
                    if with.is_empty() {
                        add(&Vec::new(), name);
                    }
                    for one in &with {
                        let Ok(choice) = self.choice(method.def_id, one, &t.elements) else { continue };
                        add(&choice, one.name_among(with.iter().copied()));
                    }
                }
                if !methods.is_empty() {
                    break;
                }
            }
        }
        found.extend(self.methods_of_owner(t));
        debug_assert!(found.iter().all(|some| tcx.visibility(some.method.def_id).is_public()));
        found
    }

    /// The methods of what `t` owns that take a whole `t`, as `fn close(self: Arc<Self>)` of `X` for an `Arc<X>`. These are there
    /// without being asked for, as long as the mark lists none.
    fn methods_of_owner(&self, t: &ExposedType) -> Vec<Offered<'tcx>> {
        let (tcx, mut found) = (self.tcx, Vec::new());
        if !self.owns_another(t) || !matches!(t.methods, Methods::All | Methods::Possible | Methods::Beside(_)) {
            return found;
        }
        let Some(ty::Adt(adt, _)) = self.derefs_to(t, t.named(), 1).map(|ty| *ty.kind()) else { return found };
        let items = tcx.inherent_impls(adt.did()).iter().flat_map(|of| tcx.associated_items(*of).in_definition_order());
        for method in items.filter(|item| item.is_method() && tcx.visibility(item.def_id).is_public()) {
            let is_picked = t.with.iter().any(|with| with.method.name == method.name());
            if is_picked || self.is_in_front(t, method.name()) || !self.takes_owner(t, method.def_id) {
                continue;
            }
            let args = self.arguments_behind(t, method.def_id, 1, &Vec::new());
            found.extend(args.map(|args| Offered { method, args, name: method.name(), of: Of { by: "", behind: 1, other: None }, impls: Vec::new() }));
        }
        found
    }

    /// Whether the `self` of the method is the type `t`, or a borrow of it.
    fn takes_owner(&self, t: &ExposedType, method: DefId) -> bool {
        let Some(Some(Ok(args))) = self.derefs_to(t, method, 1).map(|ty| generic::arguments_for(self.tcx, method, ty)) else {
            return false;
        };
        let signature = self.tcx.liberate_late_bound_regions(method, self.tcx.fn_sig(method).instantiate(self.tcx, args));
        let first = generic::normalized(self.tcx, method, signature.inputs()[0]);
        self.is_owner(t, first)
    }

    /// Whether it is an `Arc`, an `Rc`, a `Box` or a pinned `Box`, which a method can have as its `self`.
    fn owns_another(&self, t: &ExposedType) -> bool {
        let ty = t.ty(self.tcx);
        self.is_shared(ty) || ty.is_box() || self.in_pinned_box(ty).is_some()
    }

    fn is_owner(&self, t: &ExposedType, first: Ty<'tcx>) -> bool {
        if self.pin_of(t, first).is_some() {
            return true;
        }
        let own = self.erased(t.ty(self.tcx));
        [first, first.builtin_deref(true).unwrap_or(first)].into_iter().any(|ty| self.erased(ty) == own)
    }

    /// The exposed type whose method this one of `t` is, as its `self` is an owner of a `t`.
    pub(super) fn owner_with(&self, t: &ExposedType, method: DefId) -> Option<Symbol> {
        let is_it = |owner: &&ExposedType| {
            let to = self.derefs_to(owner, owner.named(), 1);
            to.is_some_and(|to| self.erased(to) == self.erased(t.ty(self.tcx))) && self.takes_owner(owner, method)
        };
        self.types.iter().filter(|owner| owner.pointer.is_none() && self.owns_another(owner)).find(is_it).map(|owner| owner.name)
    }

    /// The methods with the name that a mark can pick parameters of, behind the type.
    pub(super) fn picked_behind(&self, t: &ExposedType, name: Symbol) -> Vec<&'tcx ty::AssocItem> {
        let mut all: Vec<_> = self.methods_behind(t).into_iter().map(|some| some.method).filter(|m| m.name() == name).collect();
        all.dedup_by_key(|method| method.def_id);
        all
    }

    /// Whether the name is one of the type itself: a method, a field, or what a trait gives that the mark names.
    fn is_in_front(&self, t: &ExposedType, name: Symbol) -> bool {
        self.has_own_method(t, name)
            || self.has_method_of_traits(t, name)
            || crate::traits::METHODS.iter().any(|m| m.name == name.as_str() && m.find(self.tcx, t).is_some())
            || self.open_fields(t).iter().any(|field| field.name == name.as_str())
    }

    /// What the type derefs to after so many steps, whatever its lifetimes are. Those are named as `item` names them.
    fn derefs_to(&self, t: &ExposedType, item: DefId, levels: usize) -> Option<Ty<'tcx>> {
        let deref = self.tcx.lang_items().deref_trait()?;
        (1..=levels).try_fold(self.named_for(t, item), |ty, _| {
            let has_it = generic::implements(self.tcx, generic::env_of(self.tcx, t), deref, ty);
            let target = || Ty::new_projection(self.tcx, self.tcx.lang_items().deref_target().expect("there is one"), [ty]);
            has_it.then(|| generic::normalized(self.tcx, item, target())).filter(|ty| !ty.has_aliases())
        })
    }

    /// The type with the lifetimes of the `pub type` as those of `item`.
    fn named_for(&self, t: &ExposedType, item: DefId) -> Ty<'tcx> {
        let named = |of| ty::Region::new_late_param(self.tcx, item, ty::LateParamRegionKind::Named(of));
        let args = erased::arguments(self.tcx, t.named(), |_| erased::WORDS, |p| named(p.def_id).into());
        self.tcx.type_of(t.named()).instantiate(self.tcx, args)
    }

    fn methods_named(&self, ty: Ty<'tcx>, name: Symbol) -> Vec<&'tcx ty::AssocItem> {
        let tcx = self.tcx;
        let own = ty.ty_adt_def().map_or(&[][..], |adt| tcx.inherent_impls(adt.did()));
        let of_std = simplify_type(tcx, ty, TreatParams::InstantiateWithInfer).map_or(&[][..], |ty| tcx.incoherent_impls(ty));
        let items = own.iter().chain(of_std).flat_map(|of| tcx.associated_items(*of).filter_by_name_unhygienic(name));
        items.filter(|item| item.is_method() && tcx.visibility(item.def_id).is_public()).collect()
    }

    fn arguments_behind(
        &self,
        t: &ExposedType,
        method: DefId,
        levels: usize,
        choice: &Choice<'tcx>,
    ) -> Option<Result<GenericArgsRef<'tcx>, String>> {
        let ty = self.derefs_to(t, method, levels)?;
        let args = match generic::arguments_for(self.tcx, method, ty)? {
            Ok(args) => args,
            Err(why) => return Some(Err(why)),
        };
        let of_type: Vec<_> = match self.tcx.erase_and_anonymize_regions(ty).kind() {
            ty::Adt(_, args) => args.types().collect(),
            ty::Slice(of) => vec![*of],
            _ => Vec::new(),
        };
        Some(self.filled(method, args, t.elements.len(), &of_type, choice).ok_or_else(|| reasons::method_not_filled(None)))
    }

    /// The signature of a method of what is so many times behind `owner`, as one of `owner`: with that as `self`. And what the
    /// wrapper puts in front of it to get there.
    pub(super) fn through_deref(
        &self,
        owner: &ExposedType,
        item: DefId,
        signature: FnSig<'tcx>,
        levels: usize,
    ) -> Result<(FnSig<'tcx>, &'static str), String> {
        let tcx = self.tcx;
        let (first, rest) = signature.inputs().split_first().expect("a method has a `self`");
        let with = |own| {
            let types: Vec<_> = [own].into_iter().chain(rest.iter().copied()).chain([signature.output()]).collect();
            FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
        };
        if let Some((lifetime, mutability, lend)) = self.pin_of(owner, *first) {
            return Ok((with(Ty::new_ref(tcx, lifetime, self.named_for(owner, item), mutability)), lend));
        }
        if self.is_owner(owner, *first) {
            return Ok((signature, ""));
        }
        let ty::Ref(lifetime, _, mutability) = *first.kind() else {
            return Err(format!("its `self` is `{first}`, which `{}` only lends", owner.name));
        };
        let own = self.named_for(owner, item);
        let (to_read, to_change) = TO[levels - 1];
        let through = if mutability.is_mut() { to_change } else { to_read };
        if mutability.is_mut() {
            let trait_ = tcx.lang_items().deref_mut_trait().expect("there is one");
            let is_changed = |ty| generic::implements(tcx, generic::env_of(tcx, owner), trait_, ty);
            let all = (1..levels).map(|levels| self.derefs_to(owner, item, levels)).chain([Some(own)]);
            if !all.into_iter().all(|ty| ty.is_some_and(is_changed)) {
                return Err(format!("it needs a `&mut`, and `{}` has no `DerefMut`", owner.name));
            }
        }
        Ok((with(Ty::new_ref(tcx, lifetime, own, mutability)), through))
    }
}
