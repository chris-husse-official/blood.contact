//! The methods of the traits that a mark names: `blood::expose(traits = [Index])`.
//!
//! A trait with parameters can be there more than once, as `Index<usize>` and `Index<&K>`, and for a type as well as for
//! a borrow of it, as `&a | &b`. Each `impl` that fits says what the parameters are, and where there is more than one the
//! names of Blood say which: `index_usize` and `index_k`.

use super::Collector;
use crate::erased;
use crate::generic;
use crate::kinds::plain::take::bound_type;
use crate::marks::ExposedType;
use crate::reader;
use crate::reasons;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{
    self, GenericArg, GenericArgs, GenericArgsRef, GenericParamDefKind, ImplPolarity, Mutability, Region, Ty, TyCtxt,
    TypeVisitableExt,
};
use rustc_span::{DUMMY_SP, Symbol};
use rustc_trait_selection::regions::InferCtxtRegionExt;
use rustc_trait_selection::traits::{self, ObligationCause, ObligationCtxt};
use std::collections::HashSet;

/// A method that `Self` has from a trait or by itself.
pub struct Offered<'tcx> {
    pub method: &'tcx ty::AssocItem,
    pub args: Result<GenericArgsRef<'tcx>, String>,
    /// Its name in Blood.
    pub name: Symbol,
    pub of: Of,
    /// The `impl`s of the trait that it can be from.
    pub impls: Vec<DefId>,
}

/// What the wrapper calls `Self`.
#[derive(Clone, Copy)]
pub struct Of {
    /// What stands in front of the type where the trait is for a borrow of it.
    pub by: &'static str,
    /// Whether it is what the exposed pointer leads to, and not that itself.
    pub is_behind: bool,
}

impl Of {
    /// A method of the type's own.
    pub fn own(t: &ExposedType) -> Self {
        Of { by: "", is_behind: t.pointer.is_some() }
    }
}

/// An `impl` for the type or for a borrow of it: what the trait calls `Self` and its parameters.
struct Found<'tcx> {
    args: GenericArgsRef<'tcx>,
    of: Of,
    impls: Vec<DefId>,
}

/// How an `impl` fits with a choice for some of its parameters.
enum Fit<'tcx> {
    Not,
    /// Nothing says what these parameters are.
    Open(Vec<u32>),
    Yes(GenericArgsRef<'tcx>),
}

/// Every `impl` of a trait for a type.
#[derive(Default)]
pub(super) struct Instances<'tcx> {
    found: Vec<Found<'tcx>>,
    /// Whether there is one for an array of any length.
    has_any_length: bool,
    /// Whether there is one that fits with parameters of the trait that nothing names.
    is_open: bool,
}

/// Whether a type has a trait, as far as Blood can use it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Has {
    Yes,
    /// It has, and nothing says what the parameters of the trait are.
    Open,
    No,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The methods of the traits that the mark of `t` names. Of some with one name, each is there for the case that those in
    /// front of it cannot cross.
    pub(super) fn methods_of_traits(&self, t: &ExposedType) -> Vec<Offered<'tcx>> {
        t.traits.iter().flat_map(|of| self.methods_of_trait(t, *of)).collect()
    }

    fn methods_of_trait(&self, t: &ExposedType, of: DefId) -> Vec<Offered<'tcx>> {
        let tcx = self.tcx;
        let mut all = Vec::new();
        for method in tcx.associated_items(of).in_definition_order().filter(|item| item.is_fn()) {
            let Instances { found, has_any_length, .. } = self.instances(t, of, method.def_id);
            let mut kinds: Vec<Vec<Ty<'tcx>>> = Vec::new();
            for some in &found {
                let kind = peeled(tcx, some);
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            let name = |kind: &[Ty<'tcx>]| {
                let parts = kind.iter().map(|ty| self.named_by(t, *ty)).collect::<Vec<_>>().join("_");
                Symbol::intern(&format!("{}_{parts}", method.name()))
            };
            for (i, kind) in kinds.iter().enumerate() {
                let name_of_it = if kinds.len() == 1 { method.name() } else { name(kind) };
                let is_taken = kinds.len() > 1 && kinds[..i].iter().any(|other| name(other) == name_of_it);
                for some in found.iter().filter(|some| peeled(tcx, some) == *kind) {
                    let has_types = tcx.generics_of(method.def_id).own_requires_monomorphization();
                    let why = || match has_types {
                        true => reasons::method_not_filled(self.unknown_bound(method.def_id)),
                        false => "its bounds do not hold for this type".into(),
                    };
                    let of_type = of_type(tcx, some.args.type_at(0).peel_refs());
                    let args = GenericArgs::for_item(tcx, method.def_id, |p, _| match (some.args.get(p.index as usize), &p.kind) {
                        (Some(known), _) => *known,
                        (None, GenericParamDefKind::Lifetime) => lifetime(tcx, method.def_id, p.def_id).into(),
                        _ => tcx.mk_param_from_def(p),
                    });
                    let args = match is_taken {
                        true => Err(format!("there is another `{name_of_it}` for a type with the same name")),
                        false => self.filled(method.def_id, args, t.elements.len(), &of_type, &Vec::new()).ok_or_else(why),
                    };
                    all.push(Offered { method, args, name: name_of_it, of: some.of, impls: some.impls.clone() });
                }
            }
            if has_any_length {
                let name = Symbol::intern(&format!("{}_array", method.name()));
                all.push(Offered { method, args: Err(reasons::any_length().into()), name, of: Of::own(t), impls: Vec::new() });
            }
        }
        all
    }

    /// Whether the method is the one of [`crate::traits::METHODS`], for the value itself and no borrow of it. Of plain data Blood
    /// has those itself, but for `next`, which changes the value. `is_known` says which names the type has from there.
    pub(super) fn is_from_table(&self, some: &Offered<'tcx>, is_plain: bool, is_known: &dyn Fn(Symbol) -> bool) -> bool {
        let (tcx, of) = (self.tcx, self.tcx.parent(some.method.def_id));
        let Ok(args) = some.args else { return false };
        let of_trait: Vec<_> = args.types().take(tcx.generics_of(of).own_params.len()).map(|ty| self.erased(ty)).collect();
        if !some.of.by.is_empty() || some.of.is_behind || of_trait.iter().any(|ty| *ty != of_trait[0]) {
            return false;
        }
        let known = crate::traits::known(tcx).into_iter().find(|(method, _)| *method == some.method.def_id);
        let is_order = tcx.lang_items().eq_trait() == Some(of);
        known.is_some_and(|(_, name)| is_known(Symbol::intern(name))) || is_plain && is_order
    }

    /// Whether a method of a trait of the standard library gives a type of it that holds `Self`, as all do that make one
    /// iterator of another: `Map<Self, F>`.
    pub(super) fn gives_around_itself(&self, method: DefId) -> bool {
        let tcx = self.tcx;
        let is_of_std = tcx.trait_of_assoc(method).is_some_and(|of| reader::is_of_std(tcx, of));
        match tcx.fn_sig(method).skip_binder().output().skip_binder().kind() {
            ty::Adt(adt, args) if is_of_std && !self.is_option(*adt) && !self.is_result(*adt) => {
                args.types().any(|ty| ty.is_param(0))
            }
            _ => false,
        }
    }

    /// Whether `t` or a borrow of it has the trait, whatever its lifetimes are.
    pub fn has_trait(&self, t: &ExposedType, of: DefId) -> Has {
        match self.instances(t, of, t.named()) {
            all if all.has_any_length || !all.found.is_empty() => Has::Yes,
            all if all.is_open => Has::Open,
            _ => Has::No,
        }
    }

    /// Every `impl` of the trait for `t`. Lifetimes that the type does not have are those of `item`.
    fn instances(&self, t: &ExposedType, trait_: DefId, item: DefId) -> Instances<'tcx> {
        let tcx = self.tcx;
        let own = erased::arguments(tcx, t.named(), |_| erased::WORDS, |p| lifetime(tcx, item, p.def_id).into());
        let ty = tcx.type_of(t.named()).instantiate(tcx, own);
        let is_bare = tcx.generics_of(trait_).own_params.len() == 1;
        if is_bare && generic::implements(tcx, generic::env_of(tcx, t), trait_, t.ty(tcx)) {
            let of = Of { by: "", is_behind: false };
            let impls = tcx.non_blanket_impls_for_ty(trait_, ty).collect();
            return Instances { found: vec![Found { args: tcx.mk_args(&[ty.into()]), of, impls }], ..Default::default() };
        }
        let choices = of_type(tcx, ty);
        let (mut found, mut has_any_length, mut is_open) = (Vec::new(), false, false);
        for of in tcx.all_impls(trait_).filter(|of| tcx.impl_polarity(*of) == ImplPolarity::Positive) {
            let header = tcx.impl_trait_ref(of).instantiate_identity();
            let (by, is_for) = match *header.self_ty().kind() {
                ty::Ref(_, to, Mutability::Not) => ("&", to),
                ty::Ref(_, to, Mutability::Mut) => ("&mut ", to),
                _ => ("", header.self_ty()),
            };
            let is_possible = match is_for.kind() {
                ty::Adt(adt, _) => adt.did() == t.item || adt.is_box() && ty.is_box() && by.is_empty(),
                ty::Param(_) => by.is_empty(),
                _ => false,
            };
            if !is_possible {
                continue;
            }
            // A trait can be there for a box of a type as for the type in it.
            let is_behind = t.pointer.is_some() && is_for.ty_adt_def().is_some_and(|adt| adt.did() == t.item);
            let ty = if is_behind { t.behind(ty) } else { ty };
            // What is open can be one of the parameters of the type, as in `impl<Q: Equivalent<K>> Index<&Q>`.
            let mut tries = vec![Vec::new()];
            while let Some(picked) = tries.pop() {
                let open = match fit(tcx, of, is_for, ty, item, &picked) {
                    Fit::Not => continue,
                    Fit::Open(open) => open,
                    Fit::Yes(args) => {
                        let is_itself = args.types().skip(1).any(|other| other == args.type_at(0) && by.is_empty());
                        let is_nothing = args.types().any(|ty| ty.is_never());
                        // `From<T> for T`. In an import, one of a crate's own can say something: `Styled<Text> for Text`.
                        let says_nothing = !reasons::is_import() || reader::is_of_std(tcx, trait_);
                        let is_blanket = matches!(is_for.kind(), ty::Param(_)) && says_nothing;
                        if !(is_blanket && is_itself || is_nothing) {
                            found.push(Found { args, of: Of { by, is_behind }, impls: vec![of] });
                            break;
                        }
                        continue;
                    }
                };
                is_open = true;
                match open.iter().find(|i| !is_type(tcx, of, **i)) {
                    Some(_) => has_any_length = true,
                    None if picked.len() < 3 => {
                        tries.extend(choices.iter().rev().map(|ty| [&picked[..], &[(open[0], *ty)]].concat()));
                    }
                    None => {}
                }
            }
        }
        // `Range<usize>`, `RangeFrom<usize>` and so on say no more than two bounds do.
        let is_range = |some: &Found<'tcx>, all: &dyn Fn(Ty<'tcx>) -> bool| some.args.types().skip(1).any(all);
        let bounds = |ty: Ty<'tcx>| self.is_two_bounds(ty);
        if found.iter().any(|some| is_range(some, &bounds)) {
            let module = bound_type(tcx).and_then(|bound| tcx.opt_parent(bound));
            let other = |ty: Ty<'tcx>| ty.ty_adt_def().is_some_and(|adt| tcx.opt_parent(adt.did()) == module);
            found.retain(|some| !is_range(some, &other));
        }
        // What only borrows is better than what takes a value.
        let borrows = |some: &Found<'tcx>| {
            usize::from(some.of.by == "&") + some.args.types().skip(1).filter(|ty| ty.is_ref()).count()
        };
        found.sort_by_key(|some| std::cmp::Reverse(borrows(some)));
        Instances { found, has_any_length, is_open }
    }

    /// A range of any kind: where it starts and where it ends.
    fn is_two_bounds(&self, ty: Ty<'tcx>) -> bool {
        let is_bound = |ty: Ty<'tcx>| ty.ty_adt_def().is_some_and(|adt| Some(adt.did()) == bound_type(self.tcx));
        matches!(ty.kind(), ty::Tuple(parts) if parts.len() == 2 && parts.iter().all(is_bound))
    }

    /// The word for the type in the name of a method.
    fn named_by(&self, t: &ExposedType, ty: Ty<'tcx>) -> String {
        let tcx = self.tcx;
        if let Some(p) = erased::parameter(tcx, ty) {
            return snake(t.elements.get(p).map_or("value", |name| name.as_str()));
        }
        match *ty.kind() {
            ty::Adt(adt, _) => {
                let exposed = self.exposed_as(tcx.erase_and_anonymize_regions(ty)).map(|t| t.name);
                snake(super::last(exposed.unwrap_or(tcx.item_name(adt.did())).as_str()))
            }
            ty::Tuple(parts) => {
                if self.is_two_bounds(ty) {
                    return "range".into();
                }
                parts.iter().map(|ty| self.named_by(t, ty.peel_refs())).collect::<Vec<_>>().join("_")
            }
            ty::Slice(_) => "slice".into(),
            ty::Array(..) => "array".into(),
            ty::Bool | ty::Char | ty::Int(_) | ty::Uint(_) | ty::Float(_) | ty::Str => ty.to_string(),
            _ => "other".into(),
        }
    }
}

fn lifetime<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, of: DefId) -> Region<'tcx> {
    Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(of))
}

fn is_type(tcx: TyCtxt<'_>, of: DefId, index: u32) -> bool {
    matches!(tcx.generics_of(of).param_at(index as usize, tcx).kind, GenericParamDefKind::Type { .. })
}

/// The types that stand in `ty` as its parameters.
fn of_type<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Vec<Ty<'tcx>> {
    match tcx.erase_and_anonymize_regions(ty).kind() {
        ty::Adt(_, args) => args.types().filter(|ty| !ty.has_erased_regions()).collect(),
        _ => Vec::new(),
    }
}

/// The parameters of the trait without the borrows around them.
fn peeled<'tcx>(tcx: TyCtxt<'tcx>, some: &Found<'tcx>) -> Vec<Ty<'tcx>> {
    some.args.types().skip(1).map(|ty| tcx.erase_and_anonymize_regions(ty.peel_refs())).collect()
}

fn snake(name: &str) -> String {
    let mut all = String::new();
    let letters: Vec<char> = name.chars().collect();
    for (i, c) in letters.iter().enumerate() {
        let is_start = i > 0 && c.is_uppercase() && (letters[i - 1].is_lowercase() || letters.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if is_start && !all.ends_with('_') {
            all.push('_');
        }
        all.extend(c.to_lowercase());
    }
    all
}

/// Whether the `impl` is one for `ty` if its parameters are as `picked` says. `is_for` is its `Self` without a borrow around
/// it.
fn fit<'tcx>(
    tcx: TyCtxt<'tcx>,
    of: DefId,
    is_for: Ty<'tcx>,
    ty: Ty<'tcx>,
    item: DefId,
    picked: &[(u32, Ty<'tcx>)],
) -> Fit<'tcx> {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(generic::without_bounds());
    let ocx = ObligationCtxt::new(&infcx);
    let cause = ObligationCause::dummy();
    let mut in_type = HashSet::new();
    tcx.for_each_free_region(&is_for, |r| _ = in_type.insert(r));
    let fresh = infcx.fresh_args_for_item(DUMMY_SP, of);
    let args = GenericArgs::for_item(tcx, of, |p, _| -> GenericArg<'tcx> {
        if let Some((_, ty)) = picked.iter().find(|(index, _)| *index == p.index) {
            return (*ty).into();
        }
        match tcx.mk_param_from_def(p).as_region() {
            Some(own) if !in_type.contains(&own) => lifetime(tcx, item, p.def_id).into(),
            _ => fresh[p.index as usize],
        }
    });
    let is_for = ocx.normalize(&cause, env, ty::EarlyBinder::bind(is_for).instantiate(tcx, args));
    if ocx.eq(&cause, env, is_for, ty).is_err() {
        return Fit::Not;
    }
    let header = ocx.normalize(&cause, env, tcx.impl_trait_ref(of).instantiate(tcx, args));
    let bounds = ocx.normalize(&cause, env, tcx.predicates_of(of).instantiate(tcx, args));
    ocx.register_obligations(traits::predicates_for_generics(|_, _| cause.clone(), env, bounds));
    if !ocx.try_evaluate_obligations().is_empty() {
        return Fit::Not;
    }
    let is_open = |arg: GenericArg<'tcx>| {
        let arg = infcx.resolve_vars_if_possible(arg);
        arg.as_type().is_some_and(|ty| ty.is_ty_var()) || arg.as_const().is_some_and(|n| n.has_infer())
    };
    let open: Vec<u32> = (0..args.len()).filter(|i| is_open(args[*i])).map(|i| i as u32).collect();
    if !open.is_empty() {
        return Fit::Open(open);
    }
    if !ocx.evaluate_obligations_error_on_ambiguity().is_empty()
        || !infcx.resolve_regions(CRATE_DEF_ID, env, []).is_empty()
    {
        return Fit::Not;
    }
    infcx.fully_resolve(header.args).map_or(Fit::Not, Fit::Yes)
}
