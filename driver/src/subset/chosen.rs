//! Types that a mark picks for the parameters of a method: `blood::expose(with = [writer(D = TantivyDocument)])`.
//!
//! Where several types could be meant, nothing in the crate says which. A method that the mark names more than once is there
//! once for each: `layer(L = Retry)` and `layer(L = Timeout)` are `layer_retry` and `layer_timeout`.

use super::Collector;
use super::fills::NEW;
use super::instances::{Of, Offered};
use crate::erased;
use crate::generic;
use crate::kinds::closure::bounds::is_one;
use crate::marks::{ExposedFunction, ExposedType, Picked, PickedType, With};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClauseKind, GenericArg, GenericParamDefKind, Ty, TyCtxt, TypeVisitableExt};
use rustc_span::Symbol;

/// The number of each parameter that a mark picks, and its type, or its value.
pub type Choice<'tcx> = Vec<(u32, GenericArg<'tcx>)>;

/// What a lifetime in a picked type is for.
#[derive(Clone, Copy, PartialEq)]
enum Borrow {
    /// A `&`.
    Itself,
    /// What a type of a crate borrows.
    InType,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The public methods that the type has by itself, with what they call their parameters.
    pub(super) fn own_methods(&self, t: &ExposedType) -> Vec<Offered<'tcx>> {
        let tcx = self.tcx;
        let impls = tcx.inherent_impls(t.item).iter();
        let items = impls.flat_map(|i| tcx.associated_items(*i).in_definition_order());
        let mut found = Vec::new();
        for method in items.filter(|f| f.is_fn() && tcx.visibility(f.def_id).is_public()) {
            let with: Vec<&With> = t.with.iter().filter(|with| with.method.name == method.name()).collect();
            let mut add = |choice: &Choice<'tcx>, name| {
                let args = self.arguments(t, method.def_id, choice);
                found.extend(args.map(|args| Offered { method, args, name, of: Of::own(t), impls: Vec::new() }));
            };
            if with.is_empty() {
                add(&Vec::new(), method.name());
            }
            for one in &with {
                let Ok(choice) = self.choice(method.def_id, one, &t.elements) else { continue };
                add(&choice, one.name_among(with.iter().copied()));
            }
        }
        found.extend(self.methods_behind(t));
        found.extend(self.own_constants(t));
        found
    }

    pub(super) fn has_own_method(&self, t: &ExposedType, name: Symbol) -> bool {
        let tcx = self.tcx;
        let items = tcx.inherent_impls(t.item).iter().flat_map(|i| tcx.associated_items(*i).in_definition_order());
        items.filter(|f| f.is_fn() && tcx.visibility(f.def_id).is_public()).any(|f| f.name() == name)
    }

    pub(super) fn has_method_of_traits(&self, t: &ExposedType, name: Symbol) -> bool {
        let mut items = t.traits.iter().flat_map(|of| self.tcx.associated_items(*of).in_definition_order());
        items.any(|item| item.is_fn() && item.name() == name)
    }

    /// Reports what the marks pick that is not there.
    pub(super) fn check_with(&self, types: &[ExposedType], functions: &[ExposedFunction]) {
        let tcx = self.tcx;
        let error = |with: &With, message: String| {
            tcx.dcx().span_err(with.method.span, message);
        };
        for t in types {
            let impls = tcx.inherent_impls(t.item).iter();
            let items = impls.flat_map(|i| tcx.associated_items(*i).in_definition_order());
            let methods: Vec<_> = items.filter(|f| f.is_fn() && tcx.visibility(f.def_id).is_public()).collect();
            for (i, with) in t.with.iter().enumerate() {
                let mut of_name: Vec<_> = methods.iter().filter(|m| m.name() == with.method.name).copied().collect();
                if of_name.is_empty() {
                    of_name = self.picked_behind(t, with.method.name);
                }
                let is_of_trait = of_name.is_empty() && self.is_with_of_traits(t, with);
                if of_name.is_empty() && !is_of_trait {
                    let why = match self.has_method_of_traits(t, with.method.name) {
                        true => format!("no `impl` of a trait that the mark of `{}` names has a `{}` for what `{}` picks", t.name, with.method, with.last()),
                        false => format!("`{}` has no method `{}` of its own", t.name, with.method),
                    };
                    error(with, why);
                }
                if t.with[..i].iter().any(|other| other.method.name == with.method.name && other.name() == with.name()) {
                    error(with, format!("`{}` has `{}` twice", with.method, with.last()));
                }
                let whys = of_name.iter().filter_map(|m| self.choice(m.def_id, with, &t.elements).err());
                whys.for_each(|why| error(with, why));
            }
        }
        for (i, f) in functions.iter().enumerate() {
            for with in &f.with {
                let is_there = |other: &ExposedFunction| other.item == f.item && other.name == f.name && other.exposed_as == f.exposed_as;
                if with.method.name != f.exposed_as {
                    error(with, format!("the mark is on `{}`, and not on `{}`", f.exposed_as, with.method));
                } else if functions[..i].iter().any(is_there) {
                    error(with, format!("`{}` has `{}` twice", with.method, with.last()));
                } else if let Err(why) = self.choice(f.item, with, &[]) {
                    error(with, why);
                }
            }
        }
    }

    /// What `with` says about the parameters of `item`. A type with parameters has those of `elements` with the same name, and
    /// any other is one of the method.
    pub(super) fn choice(&self, item: DefId, with: &With, elements: &[Symbol]) -> Result<Choice<'tcx>, String> {
        self.choice_in(item, item, with, elements)
    }

    /// The same for the parameters of `of`, which is the function `item` or the `impl` that it is in.
    pub(super) fn choice_in(
        &self,
        of: DefId,
        item: DefId,
        with: &With,
        elements: &[Symbol],
    ) -> Result<Choice<'tcx>, String> {
        let tcx = self.tcx;
        let mut names = elements.to_vec();
        // Whether something can be a closure may depend on what the mark says of another.
        let types = with.types.iter().filter(|(_, picked)| !picked.is_any() && !picked.is_closure() && picked.number().is_none());
        let types: Choice<'tcx> = types.filter_map(|(name, picked)| {
            let index = parameter(tcx, of, name.name)?;
            Some((index, self.picked(item, index, picked, &mut elements.to_vec()).into()))
        }).collect();
        let choice: Result<Choice<'tcx>, _> = with.types.iter().filter(|(_, picked)| !picked.is_any()).map(|(name, picked)| {
            let index = parameter(tcx, of, name.name).ok_or_else(|| {
                format!("`{}` has no type parameter and no argument `{name}` with one", with.method)
            })?;
            let kind = &tcx.generics_of(of).param_at(index as usize, tcx).kind;
            match (kind, picked.number()) {
                (GenericParamDefKind::Const { .. }, Some(number)) => {
                    Ok((index, ty::Const::from_target_usize(tcx, number).into()))
                }
                (GenericParamDefKind::Const { .. }, None) => Err(format!("`{name}` is a number, and `{picked}` is none")),
                (_, None) if picked.is_closure() => match self.can_be_closure(item, index, &types) || is_one(tcx, item, index) {
                    true => Ok((index, tcx.mk_param_from_def(tcx.generics_of(item).param_at(index as usize, tcx)))),
                    false => Err(format!("`{name}` is a `{picked}`, and no trait of `{}` is there for closures", with.method)),
                },
                (_, Some(number)) => Err(format!("`{name}` is a type, and `{number}` is none")),
                _ => Ok((index, self.picked(item, index, picked, &mut names).into())),
            }
        }).collect();
        choice.map(|choice| self.with_what_follows(of, choice))
    }

    /// What `with` says about the parameters of the trait that `item` is a method of: `eq(other = Slow)` for `fn eq(&self, other: &Rhs)`,
    /// or `eq(Rhs = Slow)`. An `impl` can leave open what such a type has, as `impl<S, S2> PartialEq<Map<S2>> for Map<S>` does.
    pub(super) fn choice_of_trait(&self, item: DefId, with: &With, elements: &[Symbol]) -> Option<Choice<'tcx>> {
        let tcx = self.tcx;
        let of = tcx.trait_of_assoc(item)?;
        let own = &tcx.generics_of(of).own_params;
        let is_type = |p: &&ty::GenericParamDef| p.index > 0 && matches!(p.kind, GenericParamDefKind::Type { .. });
        let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
        let of_argument = |name: Symbol| {
            let at = tcx.fn_arg_idents(item).iter().position(|of| of.is_some_and(|of| of.name == name))?;
            own.iter().filter(is_type).find(|p| inputs[at].peel_refs().is_param(p.index))
        };
        let mut names = elements.to_vec();
        let all = with.types.iter().map(|(name, picked)| match picked.of {
            PickedType::Named { .. } => {
                let p = own.iter().filter(is_type).find(|p| p.name == name.name).or_else(|| of_argument(name.name))?;
                Some((p.index, self.picked(item, p.index, picked, &mut names).into()))
            }
            _ => None,
        });
        all.collect()
    }

    /// `choice` with the parameters that a bound says to be a type of one in it: `I: IntoIterator<Item = E>` has `E` from `I`.
    fn with_what_follows(&self, item: DefId, mut choice: Choice<'tcx>) -> Choice<'tcx> {
        let tcx = self.tcx;
        for bound in tcx.predicates_of(item).instantiate_identity(tcx).predicates {
            let Some(ClauseKind::Projection(of)) = bound.kind().no_bound_vars() else { continue };
            let Some(&ty::Param(p)) = of.term.as_type().map(Ty::kind) else { continue };
            let has = |p: u32| choice.iter().any(|(of, _)| *of == p);
            let is_from_chosen = matches!(of.projection_term.self_ty().kind(), ty::Param(from) if has(from.index));
            if !is_from_chosen || has(p.index) {
                continue;
            }
            let args = ty::GenericArgs::for_item(tcx, item, |p, _| {
                choice.iter().find(|(of, _)| *of == p.index).map_or_else(|| tcx.mk_param_from_def(p), |(_, is)| *is)
            });
            let part = ty::EarlyBinder::bind(of.projection_term.to_term(tcx)).instantiate(tcx, args);
            let Some(part) = part.as_type() else { continue };
            let found = generic::normalized(tcx, item, part);
            if !found.has_aliases() && !found.has_param() {
                choice.push((p.index, found.into()));
            }
        }
        choice
    }

    fn picked(&self, item: DefId, index: u32, picked: &Picked, names: &mut Vec<Symbol>) -> Ty<'tcx> {
        let tcx = self.tcx;
        // Each borrow is for a lifetime of its own, if no bound ties it to another one: see `Self::tied`.
        let mut count = 0;
        self.picked_part(picked, names, &mut |_| {
            count += 1;
            ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(NEW + index + (count << 8)))
        })
    }

    /// The type that `picked` is, or a part of it, with a lifetime from `for_call` for each borrow.
    fn picked_part(
        &self,
        picked: &Picked,
        names: &mut Vec<Symbol>,
        for_call: &mut dyn FnMut(Borrow) -> ty::Region<'tcx>,
    ) -> Ty<'tcx> {
        let tcx = self.tcx;
        let simple = |name: Symbol| erased::simple(tcx, name).expect("the mark has been checked");
        let ty = match &picked.of {
            PickedType::Any | PickedType::Number(_) | PickedType::Closure(_) => unreachable!("no type"),
            PickedType::Like => erased::asked(tcx),
            PickedType::Named { name, item: None } => simple(name.name),
            PickedType::Slice(of) => Ty::new_slice(tcx, simple(of.name)),
            PickedType::Tuple(parts) => {
                let parts: Vec<_> = parts.iter().map(|part| self.picked_part(part, names, for_call)).collect();
                Ty::new_tup(tcx, &parts)
            }
            PickedType::Function { inputs, output } => {
                // As in Rust, each borrow is one for any call.
                let mut of_call = Vec::new();
                let mut for_any = |borrow| {
                    // The type says by which `impl` something is a closure, and that has a parameter here, `fn(P)`, which no type with
                    // a lifetime for any call fits. What the closure gets is what the `impl` says, for any call too.
                    if borrow == Borrow::InType {
                        return tcx.lifetimes.re_static;
                    }
                    let kind = ty::BoundRegionKind::Anon;
                    of_call.push(ty::BoundVariableKind::Region(kind));
                    ty::Region::new_bound(tcx, ty::INNERMOST, ty::BoundRegion { var: ty::BoundVar::from_usize(of_call.len() - 1), kind })
                };
                let inputs: Vec<_> = inputs.iter().map(|part| self.picked_part(part, names, &mut for_any)).collect();
                // What it gives borrows from what it gets.
                let first = ty::Region::new_bound(tcx, ty::INNERMOST, ty::BoundRegion { var: ty::BoundVar::ZERO, kind: ty::BoundRegionKind::Anon });
                let lender = if of_call.is_empty() { tcx.lifetimes.re_static } else { first };
                let output = output.as_deref().map_or(tcx.types.unit, |part| self.picked_part(part, names, &mut |_| lender));
                let signature = tcx.mk_fn_sig(inputs, output, false, rustc_hir::Safety::Safe, rustc_abi::ExternAbi::Rust);
                Ty::new_fn_ptr(tcx, ty::Binder::bind_with_vars(signature, tcx.mk_bound_variable_kinds(&of_call)))
            }
            PickedType::Named { item: Some(def), .. } => {
                let args = ty::GenericArgs::for_item(tcx, *def, |p, _| match p.kind {
                    GenericParamDefKind::Type { .. } => {
                        let number = names.iter().position(|name| *name == p.name).unwrap_or_else(|| {
                            names.push(p.name);
                            names.len() - 1
                        });
                        erased::stand_in(tcx, erased::WORDS, number, erased::is_copy(tcx, *def, p.index)).into()
                    }
                    _ => for_call(Borrow::InType).into(),
                });
                tcx.type_of(*def).instantiate(tcx, args)
            }
        };
        match picked.by {
            None => ty,
            Some(mutability) => Ty::new_ref(tcx, for_call(Borrow::Itself), ty, mutability),
        }
    }

    /// What the mark of a free function picks.
    pub(super) fn choice_of(&self, f: &ExposedFunction) -> Choice<'tcx> {
        f.with.first().and_then(|with| self.choice(f.item, with, &[]).ok()).unwrap_or_default()
    }

    /// The type parameters of a free function for which `args` has new ones. Those of a type that a mark picks are called as
    /// its `pub type` calls them, if the function calls none of its own so.
    pub(super) fn parameters_of(&self, f: &ExposedFunction, args: ty::GenericArgsRef<'tcx>) -> Vec<Symbol> {
        let tcx = self.tcx;
        let mut all = erased::new_parameters(tcx, f.item, args, &[]);
        let mut names: Vec<Symbol> = Vec::new();
        let picked = f.with.first().map_or(&[][..], |with| &with.types);
        for def in picked.iter().flat_map(|(_, picked)| picked.items()) {
            let of_type = tcx.generics_of(def).own_params.iter();
            for p in of_type.filter(|p| matches!(p.kind, GenericParamDefKind::Type { .. })) {
                if !names.contains(&p.name) {
                    names.push(p.name);
                }
            }
        }
        for (i, name) in names.into_iter().enumerate().take(all.len()) {
            if !all.contains(&name) {
                all[i] = name;
            }
        }
        all
    }

    /// How the wrappers name a type that a mark picks.
    pub(super) fn path_of(&self, ty: Ty<'tcx>) -> Option<String> {
        if let Some(object) = self.objects.get(&self.erased(ty)) {
            return Some(object.path.clone());
        }
        match ty.kind() {
            _ if erased::is_asked(self.tcx, ty) => Some(erased::path_of_asked()),
            ty::Adt(adt, _) if self.tcx.is_lang_item(adt.did(), rustc_hir::LangItem::String) => Some("rt::string::String".into()),
            ty::Adt(adt, args) if args.is_empty() => self.paths.get(&adt.did()).cloned(),
            _ if ty.is_primitive() => Some(ty.to_string()),
            ty::Tuple(parts) => {
                let parts: Option<Vec<String>> = parts.iter().map(|part| Some(self.path_of(part)? + ",")).collect();
                Some(format!("({})", parts?.join(" ")))
            }
            _ => None,
        }
    }

    /// Why the types of `with` are none for `item`, if they are the reason that it has no arguments.
    pub(super) fn why_not_with(&self, with: &With) -> String {
        let picked: Vec<_> = with.types.iter().map(|(name, picked)| format!("`{name}` cannot be `{picked}`")).collect();
        format!("{}: the bounds of `{}` do not hold then", picked.join(", and "), with.method)
    }
}

/// The parameter of `item` with the name, or the one that is the type of the argument with the name.
fn parameter(tcx: TyCtxt<'_>, item: DefId, name: Symbol) -> Option<u32> {
    let own = &tcx.generics_of(item).own_params;
    let types = own.iter().filter(|p| matches!(p.kind, GenericParamDefKind::Type { .. }));
    if let Some(p) = own.iter().find(|p| p.name == name && !matches!(p.kind, GenericParamDefKind::Lifetime)) {
        return Some(p.index);
    }
    if !tcx.def_kind(item).is_fn_like() {
        return None;
    }
    let at = tcx.fn_arg_idents(item).iter().position(|of| of.is_some_and(|of| of.name == name))?;
    let ty = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs()[at];
    types.clone().find(|p| ty.walk().any(|part| part.as_type().is_some_and(|ty| ty.is_param(p.index)))).map(|p| p.index)
}
