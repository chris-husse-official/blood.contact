//! Trait objects: `&dyn Shape`, `&mut dyn Shape` and `Box<dyn Shape>`, and the ways from a value to one of them.
//!
//! A `&dyn Shape` is two words that only Rust understands, so Blood has it as an object. The driver writes a struct around it
//! into the crate, `Rust.DynShape` in Blood, or `Rust.MutShape` for a `&mut`, and a function that takes or gives one has the
//! struct instead, and so has a closure that gets one: see [`crate::given`]. A `Box<dyn Shape>` for which the crate has no name is
//! a `Rust.BoxShape`.
//!
//! Blood has no list of borrows. So `&[&dyn Shape]` and `Vec<&dyn Shape>` are a struct as well, `Rust.DynShapeList`, or
//! `Rust.MutShapeList` for a list of `&mut dyn Shape`, which starts empty and borrows all that was put into it.
//!
//! Every exposed type with the trait has a way into each of these, a function that is called after the type:
//! `Rust.DynShape.from_square(square)`. It is a function of Rust's like any other, and what it gives borrows what it got.
//!
//! Nobody sees in a trait object that there are values of Blood in it. Each such value borrows nothing and may go to any thread, or
//! Blood lets it into no type of Rust's, so the trait object need not say so. What the trait asks of the values, the type with
//! them has to ask as well, as for every function that takes it.

use crate::borrows;
use crate::erased;
use crate::generic;
use super::boxed::boxed_as;
use super::implemented::Boxed;
use crate::given::{self, Around, Dynamic, Lent, Writer};
use crate::marks::ExposedType;
use crate::reasons;
use crate::kinds::closure::bounds::Bounds;
use crate::subset::{Collector, Skipped, snake};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, Region, Ty, TyCtxt, TypeVisitableExt};
use rustc_span::{Symbol, sym};

/// What owns a value of a type that it does not say.
#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Box,
    Arc,
    Rc,
}

impl Owner {
    fn name(self) -> &'static str {
        match self {
            Owner::Box => "Box",
            Owner::Arc => "Arc",
            Owner::Rc => "Rc",
        }
    }

    /// What makes one, up to the value.
    fn new(self) -> &'static str {
        match self {
            Owner::Box => "rt::boxed::Box::new(",
            Owner::Arc => "rt::sync::Arc::new(",
            Owner::Rc => "rt::rc::Rc::new(",
        }
    }
}

/// What leads to a `dyn`.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Ref,
    Mut,
    Owner(Owner),
}

/// A `dyn` behind a pointer.
struct Object<'tcx> {
    by: By,
    /// That of the borrow.
    outer: Option<Region<'tcx>>,
    says: &'tcx ty::List<ty::PolyExistentialPredicate<'tcx>>,
    /// That of what the `dyn` holds.
    inner: Region<'tcx>,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The trait object that the type is, if Blood can have it. Closures have a way of their own.
    fn trait_object(&self, ty: Ty<'tcx>) -> Option<Object<'tcx>> {
        let tcx = self.tcx;
        let (by, outer, to) = match *ty.kind() {
            ty::Ref(outer, to, mutability) => (if mutability.is_mut() { By::Mut } else { By::Ref }, Some(outer), to),
            ty::Adt(adt, args) => {
                let is = |name| tcx.is_diagnostic_item(name, adt.did());
                let owner = match () {
                    _ if adt.is_box() => Owner::Box,
                    _ if is(sym::Arc) => Owner::Arc,
                    _ if is(sym::Rc) => Owner::Rc,
                    _ => return None,
                };
                (By::Owner(owner), None, args.type_at(0))
            }
            _ => return None,
        };
        let ty::Dynamic(says, inner) = *to.kind() else { return None };
        let principal = says.principal()?;
        let is_any = tcx.is_diagnostic_item(sym::Any, principal.def_id());
        let borrows = |part: ty::GenericArg<'tcx>| {
            part.as_region().is_some() || part.as_type().is_some_and(|ty| !borrows::lifetimes(tcx, ty).is_empty())
        };
        let is_plain = says.iter().all(|says| match says.no_bound_vars() {
            Some(ty::ExistentialPredicate::Trait(of)) => !of.args.iter().any(borrows) && !of.has_param(),
            Some(ty::ExistentialPredicate::Projection(of)) => !of.args.iter().any(borrows) && !of.has_param() && of.term.as_type().is_some_and(|ty| !borrows(ty.into())),
            Some(ty::ExistentialPredicate::AutoTrait(_)) => true,
            None => false,
        });
        (is_plain && !is_any && tcx.fn_trait_kind_from_def_id(principal.def_id()).is_none())
            .then_some(Object { by, outer, says, inner })
    }

    /// The box for a parameter with these `bounds`, if it has them itself: `Box<dyn Iterator<Item = T>>` for an
    /// `impl Iterator<Item = T>`. What Blood puts into it, it has implemented.
    pub fn box_for(&self, bounds: &[ty::Clause<'tcx>], is_it: impl Fn(Ty<'tcx>) -> bool) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        // An import has no name for one, and nobody there has written it.
        if reasons::is_import() {
            return None;
        }
        let of_it = || bounds.iter().filter_map(|bound| bound.as_trait_clause()).filter(|bound| is_it(bound.skip_binder().self_ty()));
        let is_size = |of| [LangItem::Sized, LangItem::MetaSized, LangItem::PointeeSized].iter().any(|item| tcx.is_lang_item(of, *item));
        let (autos, others): (Vec<_>, Vec<_>) = of_it().filter(|bound| !is_size(bound.def_id())).partition(|bound| tcx.trait_is_auto(bound.def_id()));
        let [one] = others[..] else { return None };
        if !tcx.is_dyn_compatible(one.def_id()) || tcx.fn_trait_kind_from_def_id(one.def_id()).is_some() {
            return None;
        }
        // Where a box is, and not what is in it.
        if tcx.is_diagnostic_item(sym::Pointer, one.def_id()) {
            return None;
        }
        let principal = one.map_bound(|one| ty::ExistentialPredicate::Trait(ty::ExistentialTraitRef::erase_self_ty(tcx, one.trait_ref)));
        let gives = bounds.iter().filter_map(|bound| bound.as_projection_clause()).filter(|bound| is_it(bound.skip_binder().self_ty()));
        let gives = gives.map(|bound| bound.map_bound(|bound| ty::ExistentialPredicate::Projection(ty::ExistentialProjection::erase_self_ty(tcx, bound))));
        let autos = autos.iter().map(|auto| ty::Binder::dummy(ty::ExistentialPredicate::AutoTrait(auto.def_id())));
        let boxed = boxed_as(tcx, &[principal].into_iter().chain(gives).chain(autos).collect(), tcx.lifetimes.re_static);
        if boxed.has_param() || boxed.has_aliases() || boxed.has_escaping_bound_vars() {
            return None;
        }
        self.trait_object(boxed)?;
        let has = one.map_bound(|one| one.with_replaced_self_ty(tcx, boxed));
        generic::holds(tcx, generic::without_bounds(tcx), has).then_some(boxed)
    }

    /// Notes each trait object in the signature of `item` that has no name yet, and in what its closures get.
    pub fn name_trait_objects(&self, item: DefId, signature: FnSig<'tcx>, closures: &Bounds<'tcx>) {
        let gives = self.parts_of_result(signature.output());
        let given = signature.inputs().iter().flat_map(|ty| self.given_to_closures(item, *ty));
        let given = given.chain(closures.parameters()).flat_map(|all| match *all.kind() {
            ty::Tuple(all) => all.to_vec(),
            _ => Vec::new(),
        });
        let all: Vec<_> = signature.inputs().iter().copied().chain(gives).chain(given).collect();
        all.into_iter().for_each(|ty| self.name_inside(ty, true));
    }

    /// What each closure gets that `ty` says itself, as `&dyn Fn(A)` and `fn(A)` do.
    fn given_to_closures(&self, item: DefId, ty: Ty<'tcx>) -> Vec<Ty<'tcx>> {
        let tcx = self.tcx;
        let parts = ty.walk().filter_map(|part| part.as_type());
        let gets = parts.filter_map(|part| match *part.kind() {
            ty::FnPtr(signature, _) => Some(signature.map_bound(|of| Ty::new_tup(tcx, of.inputs()))),
            ty::Dynamic(says, _) => {
                let principal = says.principal().filter(|of| tcx.fn_trait_kind_from_def_id(of.def_id()).is_some())?;
                Some(principal.map_bound(|of| of.args.type_at(0)))
            }
            _ => None,
        });
        gets.map(|gets| generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, gets))).collect()
    }

    /// The `&dyn Shape` in a `&[&dyn Shape]` or a `Vec<&dyn Shape>`, or the same with a `&mut`.
    fn in_list(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let of = match *ty.kind() {
            ty::Ref(_, list, _) => match *list.kind() {
                ty::Slice(of) => of,
                _ => return None,
            },
            ty::Adt(adt, args) if self.is_vec(adt) => args.type_at(0),
            _ => return None,
        };
        self.trait_object(of).filter(|object| object.outer.is_some()).map(|_| of)
    }

    /// The same for what the type is made of: in an `Option`, a list, a tuple, or lent as `&Box<dyn Shape>`.
    fn name_inside(&self, ty: Ty<'tcx>, is_lent: bool) {
        let tcx = self.tcx;
        if let Some(of) = self.in_list(ty).filter(|_| is_lent) {
            if self.struct_around(of, true).is_none() {
                self.name_lent(&self.trait_object(of).expect("it is one"), true);
            }
            return;
        }
        if let Some(object) = self.trait_object(ty) {
            return match object.by {
                By::Ref | By::Mut if is_lent && self.struct_for(ty).is_none() => self.name_lent(&object, false),
                By::Owner(_) if self.exposed_as(ty).is_none() => self.name_owned(ty, &object),
                _ => {}
            };
        }
        match *ty.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => self.name_inside(args.type_at(0), is_lent),
            ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Vec, adt.did()) => self.name_inside(args.type_at(0), false),
            ty::Slice(of) | ty::Array(of, _) | ty::Ref(_, of, _) => self.name_inside(of, false),
            ty::Tuple(all) => all.iter().for_each(|of| self.name_inside(of, false)),
            _ => {}
        }
    }

    fn behind_option(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        match *ty.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => args.type_at(0),
            _ => ty,
        }
    }

    fn name_of_object(&self, by: &str, object: &Object<'tcx>) -> String {
        let tcx = self.tcx;
        let mut name = format!("Rust.{by}");
        for says in object.says.iter() {
            match says.skip_binder() {
                ty::ExistentialPredicate::Trait(of) => {
                    name += tcx.item_name(of.def_id).as_str();
                    of.args.types().for_each(|ty| name += &self.words(ty));
                }
                ty::ExistentialPredicate::Projection(of) => name += &of.term.as_type().map_or(String::new(), |ty| self.words(ty)),
                ty::ExistentialPredicate::AutoTrait(of) => name += tcx.item_name(of).as_str(),
            }
        }
        name
    }

    fn name_lent(&self, object: &Object<'tcx>, is_list: bool) {
        let outer = object.outer.expect("that of a borrow");
        let of = Ty::new_dynamic(self.tcx, object.says, object.inner);
        let Some(of) = Writer::new(self, vec![outer, object.inner], &[]).source(of) else { return };
        let (by, around, list) = match object.by {
            By::Mut if is_list => ("Mut", Around::List { is_mut: true }, "List"),
            By::Mut => ("Mut", Around::Mut, ""),
            _ if is_list => ("Dyn", Around::List { is_mut: false }, "List"),
            _ => ("Dyn", Around::Ref, ""),
        };
        // One that lends for ever to whoever asks differs from one that does not.
        let is_always = object.says.principal_def_id().is_some_and(|of| is_static(self.tcx, of));
        let lent = Lent { around, is_always_static: is_always, of };
        let more = if object.inner.is_static() && !is_always { "Static" } else { "" };
        self.add_lent(self.name_of_object(by, object) + more + list, lent);
        // A value that Blood itself holds, which has no address in Rust, goes into a box first.
        let inner = self.tcx.lifetimes.re_static;
        let boxed = Ty::new_box(self.tcx, Ty::new_dynamic(self.tcx, object.says, inner));
        if self.exposed_as(boxed).is_none() {
            self.name_owned(boxed, &Object { by: By::Owner(Owner::Box), outer: None, inner, ..*object });
        }
    }

    fn name_owned(&self, ty: Ty<'tcx>, object: &Object<'tcx>) {
        let By::Owner(owner) = object.by else { return };
        let lifetimes = if object.inner.is_static() { Vec::new() } else { vec![object.inner] };
        self.give(self.free_name(self.name_of_object(owner.name(), object)), ty, lifetimes, Default::default());
    }

    fn free_name(&self, name: String) -> String {
        let given = self.given.borrow();
        let numbered = (2..).map(|n| format!("{name}{n}"));
        let mut all = [name.clone()].into_iter().chain(numbered);
        all.find(|name| !given.has(name)).expect("there is no end of them")
    }

    pub fn add_lent(&self, name: String, lent: Lent) {
        let of = given::Object::Lent(lent);
        if self.given.borrow().objects.iter().any(|some| some.of == of) {
            return;
        }
        let name = self.free_name(name);
        self.given.borrow_mut().objects.push(Dynamic { name, of, ways: String::new(), items: String::new() });
        self.is_given_more.set(true);
    }

    /// Notes the ways into the exposed type `t`.
    fn add_ways(&self, t: &ExposedType, lifetimes: usize, ways: String, items: String) {
        let mut given = self.given.borrow_mut();
        let known = given.objects.iter_mut().find(|some| t.name.as_str() == some.name);
        match known {
            Some(known) if known.ways == ways && known.items == items => return,
            Some(known) => (known.ways, known.items) = (ways, items),
            None if ways.is_empty() => return,
            None => {
                let of = given::Object::Owned { path: self.paths[&t.named()].clone(), lifetimes, types: t.elements.iter().map(Symbol::to_string).collect() };
                given.objects.push(Dynamic { name: t.name.to_string(), of, ways, items });
            }
        }
        self.is_given_more.set(true);
    }

    /// The exposed struct of the driver's own that stands for the borrow `ty`, and its lifetimes.
    fn struct_for(&self, ty: Ty<'tcx>) -> Option<(&ExposedType, Vec<Region<'tcx>>)> {
        self.struct_around(ty, false)
    }

    /// The same, or the one that stands for a list of such borrows.
    fn struct_around(&self, ty: Ty<'tcx>, is_list: bool) -> Option<(&ExposedType, Vec<Region<'tcx>>)> {
        let object = self.trait_object(ty).filter(|object| object.outer.is_some())?;
        // Whose lifetime is that of what the `dyn` holds.
        let holds = |of: &Object<'tcx>| (of.inner.is_static(), Some(of.inner) == of.outer);
        let found = self.types.iter().find(|t| {
            self.lent_by(t).is_some_and(|own| {
                let listed = self.in_list(own);
                if listed.is_some() != is_list {
                    return false;
                }
                let own = listed.unwrap_or(own);
                // One around data has none: see `place/lent.rs`.
                self.trait_object(own).is_some_and(|of| self.erased(own) == self.erased(ty) && holds(&of) == holds(&object))
            })
        })?;
        Some((found, object.outer.into_iter().chain((holds(&object) == (false, false)).then_some(object.inner)).collect()))
    }

    /// The borrow that the struct `t` is around, if the driver has made it up.
    pub fn lent_by(&self, t: &ExposedType) -> Option<Ty<'tcx>> {
        if !t.is_given || t.alias.is_some() {
            return None;
        }
        let field = self.tcx.adt_def(t.item).all_fields().next()?;
        Some(self.tcx.type_of(field.did).instantiate_identity())
    }

    /// The driver's own struct for the borrow `ty` or a list of them, and its path, for a value that Rust gives.
    pub fn as_struct(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, String)> {
        // A slice of them is somebody else's, and the struct has a list of its own.
        let list = self.in_list(ty).filter(|_| ty.ty_adt_def().is_some());
        let (t, lifetimes) = self.struct_around(list.unwrap_or(ty), list.is_some())?;
        Some((self.struct_type(t, &lifetimes), self.paths[&t.named()].clone()))
    }

    /// The same for what a closure gets, which can be an `Option` of it: with what stands before and after the value.
    pub fn as_given(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, (String, String))> {
        let of = self.behind_option(ty);
        let (new, path) = self.as_struct(of)?;
        let ty::Adt(option, _) = *ty.kind() else { return Some((new, (format!("{path}("), ")".into()))) };
        if of == ty {
            return Some((new, (format!("{path}("), ")".into())));
        }
        Some((Ty::new_adt(self.tcx, option, self.tcx.mk_args(&[new.into()])), (String::new(), format!(".map({path})"))))
    }

    pub fn struct_type(&self, t: &ExposedType, lifetimes: &[Region<'tcx>]) -> Ty<'tcx> {
        let args: Vec<_> = lifetimes.iter().map(|lifetime| (*lifetime).into()).collect();
        Ty::new_adt(self.tcx, self.tcx.adt_def(t.item), self.tcx.mk_args(&args))
    }

    /// The signature with the driver's own struct for each parameter that is a borrowed trait object, or a list of them.
    pub fn with_trait_objects(&self, signature: FnSig<'tcx>) -> FnSig<'tcx> {
        let tcx = self.tcx;
        let inputs = signature.inputs().iter().map(|ty| {
            let of = self.behind_option(*ty);
            let list = self.in_list(of);
            let Some((t, lifetimes)) = self.struct_around(list.unwrap_or(of), list.is_some()) else { return *ty };
            let mut new = self.struct_type(t, &lifetimes);
            if let (Some(_), ty::Ref(lifetime, _, mutability)) = (list, of.kind()) {
                new = Ty::new_ref(tcx, *lifetime, new, *mutability);
            }
            if of == *ty {
                return new;
            }
            let ty::Adt(option, _) = *ty.kind() else { unreachable!("an `Option`") };
            Ty::new_adt(tcx, option, tcx.mk_args(&[new.into()]))
        });
        let types: Vec<_> = inputs.chain([signature.output()]).collect();
        FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
    }

    /// What the wrapper puts behind each argument that is the driver's own struct. The functions of that, whose `owner` it is, have it
    /// as `self`, and take it as it is.
    pub fn unwrapped(&self, owner: Option<&ExposedType>, signature: FnSig<'tcx>) -> Vec<(usize, &'static str)> {
        let is_own = owner.is_some_and(|owner| self.lent_by(owner).is_some());
        let lent_by = |ty: Ty<'tcx>| self.lent_by(ty.ty_adt_def().and_then(|adt| self.exposed(adt.did()))?);
        let in_it = |ty: Ty<'tcx>| match *ty.kind() {
            ty::Ref(_, of, by) => lent_by(of).filter(|of| self.in_list(*of).is_some()).map(|_| match by.is_mut() {
                true => (".0.as_mut_slice()", ".map(|of| of.0.as_mut_slice())"),
                false => (".0.as_slice()", ".map(|of| of.0.as_slice())"),
            }),
            _ => lent_by(ty).map(|_| (".0", ".map(|of| of.0)")),
        };
        let inputs = signature.inputs().iter().enumerate().skip(is_own.into());
        let inputs = inputs.map(|(i, ty)| (i, *ty, self.behind_option(*ty)));
        inputs.filter_map(|(i, ty, of)| in_it(of).map(|(one, some)| (i, if of == ty { one } else { some }))).collect()
    }

    /// Finds the ways into every trait object that has a name.
    pub fn find_ways(&mut self) {
        let mut skipped = Vec::new();
        for t in self.types {
            self.scope = t.elements.clone();
            if t.pointer.is_some() || self.paths.get(&t.named()).is_none() {
                continue;
            }
            let ty = self.lent_by(t).unwrap_or(t.ty(self.tcx));
            let Some(object) = self.trait_object(ty) else { continue };
            // One with parameters says which values a method gets and gives: nothing else does.
            let from = self.types.iter().filter(|_| t.elements.is_empty());
            let mut ways: Vec<String> = from.filter_map(|from| self.way(t, &object, from)).collect();
            ways.sort();
            let count = self.tcx.generics_of(t.named()).count() - t.elements.len();
            let mut items = String::new();
            if let By::Owner(owner) = object.by {
                let name = format!("Implemented__0{}", t.name.as_str().replace('.', "__0"));
                let of = Ty::new_dynamic(self.tcx, object.says, object.inner);
                match self.implemented(&Boxed { name: &name, of, new: owner.new(), scope: &t.elements }) {
                    Ok(implemented) => {
                        ways.push(implemented.new);
                        items = implemented.items;
                    }
                    Err(why) => skipped.push(Skipped::new(format!("{}::new", t.name), format!("Blood cannot implement the trait: {why}"))),
                }
            }
            self.add_ways(t, count, ways.concat(), items);
        }
        self.skipped.extend(skipped);
    }

    /// The source of the function that makes the trait object `t` of a `from`, if there can be one.
    fn way(&self, t: &ExposedType, object: &Object<'tcx>, from: &ExposedType) -> Option<String> {
        let tcx = self.tcx;
        if from.pointer.is_some() || self.lent_by(from).is_some() || from.name == t.name {
            return None;
        }
        let (of, count) = (from.ty(tcx), tcx.generics_of(from.named()).count() - from.elements.len());
        // What the `dyn` holds is `'static`, and Blood cannot promise that of what borrows.
        if count > 0 && object.inner.is_static() {
            return None;
        }
        let boxed = self.trait_object(of).filter(|own| matches!(own.by, By::Owner(_)));
        if boxed.is_some() && !from.elements.is_empty() {
            return None;
        }
        let values = self.values_with(from, of, object.says)?;
        let is_mut = object.by == By::Mut;
        match &boxed {
            // What is in a box of the same.
            Some(boxed) => {
                let of = |says| self.erased(Ty::new_dynamic(tcx, says, object.inner));
                let is_same = of(boxed.says) == of(object.says);
                if object.outer.is_none() || !is_same || is_mut && boxed.by != By::Owner(Owner::Box) {
                    return None;
                }
            }
            None => {
                let env = generic::env_of(tcx, from);
                if from.is_given || !object.says.iter().all(|says| generic::holds(tcx, env, says.with_self_ty(tcx, of))) {
                    return None;
                }
            }
        }
        let (path, name) = (self.paths.get(&from.named())?, snake(&from.name.as_str().replace("Rust.", "").replace('.', "")));
        // What it borrows itself may live longer than the trait object says.
        let held = if Some(object.inner) == object.outer { "'b" } else { "'a1" };
        let list = |all: Vec<String>| if all.is_empty() { String::new() } else { format!("<{}>", all.join(", ")) };
        let own = list((held == "'b" && count > 0).then(|| held.to_string()).into_iter().chain(values).collect());
        let path = format!("{path}{}", list(vec![held.to_string(); count].into_iter().chain(from.elements.iter().map(Symbol::to_string)).collect()));
        let through = if boxed.is_some() { "**" } else { "*" };
        Some(match object.by {
            By::Ref => format!("        pub fn from_{name}{own}(of: &'a0 {path}) -> Self {{ Self(&{through}of) }}\n"),
            By::Mut => format!("        pub fn from_{name}{own}(of: &'a0 mut {path}) -> Self {{ Self(&mut {through}of) }}\n"),
            By::Owner(owner) => format!("        fn from_{name}{own}(of: {path}) -> Self {{ {}of) }}\n", owner.new()),
        })
    }

    /// The type parameters of `from`, each with what the type asks of its values, and what it takes that `ty` is what `says` says.
    /// `None`: no bound in the module would be that.
    fn values_with(&self, from: &ExposedType, ty: Ty<'tcx>, says: &ty::List<ty::PolyExistentialPredicate<'tcx>>) -> Option<Vec<String>> {
        let tcx = self.tcx;
        if from.elements.is_empty() {
            return Some(Vec::new());
        }
        let bounds: Vec<_> = says.iter().map(|says| says.with_self_ty(tcx, ty)).collect();
        let mut needs = erased::needs(tcx, &bounds).ok()?;
        needs.extend(erased::written(tcx, from).ok()?);
        let of = |p: usize| {
            let own = needs.iter().filter(|(of, need)| *of == p && ![erased::OWN_IMPL, erased::GIVEN].contains(need));
            let own = own.map(|(_, need)| given::bound_for(need));
            // What every value of Blood is.
            let always = ["'static", "rt::marker::Send", "rt::marker::Sync", "rt::marker::Unpin"].map(Some);
            let all: Option<Vec<_>> = always.into_iter().chain(own).collect();
            Some(format!("{}: {}", from.elements[p], all?.join(" + ")))
        };
        (0..from.elements.len()).map(of).collect()
    }

    /// What a type is called inside of a name. That of a type parameter says nothing.
    pub fn words(&self, ty: Ty<'tcx>) -> String {
        let mut all = String::new();
        let mut parts = ty.walk();
        while let Some(part) = parts.next() {
            let Some(part) = part.as_type() else { continue };
            let name = match part.kind() {
                // It has parameters of its own.
                _ if erased::parameter(self.tcx, part).is_some() => {
                    parts.skip_current_subtree();
                    continue;
                }
                ty::Adt(adt, _) => self.tcx.item_name(adt.did()),
                _ if part.is_primitive() || part.is_str() => Symbol::intern(&part.to_string()),
                _ => continue,
            };
            let mut letters = name.as_str().chars();
            all.extend(letters.next().into_iter().flat_map(char::to_uppercase).chain(letters));
        }
        all
    }
}

/// Whether only what borrows nothing can have the trait, `trait Query: 'static`.
fn is_static(tcx: TyCtxt<'_>, of: DefId) -> bool {
    let all = rustc_type_ir::elaborate::supertrait_def_ids(tcx, of);
    all.flat_map(|of| tcx.predicates_of(of).predicates).any(|(says, _)| match says.as_type_outlives_clause().map(ty::Binder::skip_binder) {
        Some(ty::OutlivesPredicate(ty, lifetime)) => ty.is_param(0) && lifetime.is_static(),
        None => false,
    })
}
