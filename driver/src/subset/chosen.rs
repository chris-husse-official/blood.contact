//! Types that a mark picks for the parameters of a method: `blood::expose(with = [writer(D = TantivyDocument)])`.
//!
//! Where several types could be meant, nothing in the crate says which. A method that the mark names more than once is there
//! once for each: `layer(L = Retry)` and `layer(L = Timeout)` are `layer_retry` and `layer_timeout`.

use super::Collector;
use super::fills::NEW;
use super::instances::{Of, Offered};
use crate::erased;
use crate::marks::{ExposedFunction, ExposedType, Picked, With};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, GenericParamDefKind, Ty, TyCtxt};
use rustc_span::Symbol;

/// The number of each parameter that a mark picks, and its type.
pub(super) type Choice<'tcx> = Vec<(u32, Ty<'tcx>)>;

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
                found.extend(args.map(|args| Offered { method, args, name, of: Of::own(t) }));
            };
            if with.is_empty() {
                add(&Vec::new(), method.name());
            }
            for one in &with {
                let Ok(choice) = self.choice(method.def_id, one, &t.elements) else { continue };
                add(&choice, if with.len() == 1 { method.name() } else { one.name() });
            }
        }
        found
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
                let of_name: Vec<_> = methods.iter().filter(|m| m.name() == with.method.name).collect();
                if of_name.is_empty() {
                    error(with, format!("`{}` has no method `{}` of its own", t.name, with.method));
                }
                if t.with[..i].iter().any(|other| other.method.name == with.method.name && other.name() == with.name()) {
                    error(with, format!("`{}` has `{}` twice", with.method, with.last()));
                }
                let whys = of_name.iter().filter_map(|m| self.choice(m.def_id, with, &t.elements).err());
                whys.for_each(|why| error(with, why));
            }
        }
        for f in functions {
            for with in &f.with {
                if with.method.name != f.name {
                    error(with, format!("the mark is on `{}`, and not on `{}`", f.name, with.method));
                } else if let Err(why) = self.choice(f.item, with, &[]) {
                    error(with, why);
                }
            }
        }
    }

    /// What `with` says about the parameters of `item`. A type with parameters has those of `elements` with the same name.
    pub(super) fn choice(&self, item: DefId, with: &With, elements: &[Symbol]) -> Result<Choice<'tcx>, String> {
        let tcx = self.tcx;
        with.types.iter().map(|(name, picked)| {
            let index = parameter(tcx, item, name.name).ok_or_else(|| {
                format!("`{}` has no type parameter and no argument `{name}` with one", with.method)
            })?;
            Ok((index, self.picked(item, index, picked, elements)?))
        }).collect()
    }

    fn picked(&self, item: DefId, index: u32, picked: &Picked, elements: &[Symbol]) -> Result<Ty<'tcx>, String> {
        let tcx = self.tcx;
        // Each borrow ends with the call: see `is_for_call`.
        let mut count = 0;
        let mut for_call = || {
            count += 1;
            ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(NEW + index + (count << 8)))
        };
        let ty = match picked.item {
            None => erased::simple(tcx, picked.name.name).expect("the mark has been checked"),
            Some(def) => {
                let parameters = &tcx.generics_of(def).own_params;
                let places: Vec<Option<usize>> = parameters.iter().map(|p| elements.iter().position(|e| *e == p.name)).collect();
                let types = parameters.iter().zip(&places).filter(|(p, _)| matches!(p.kind, GenericParamDefKind::Type { .. }));
                if let Some((p, _)) = types.into_iter().find(|(_, place)| place.is_none()) {
                    return Err(format!("`{}` has a parameter `{}`, which this type does not have", picked.name, p.name));
                }
                let args = ty::GenericArgs::for_item(tcx, def, |p, _| match places[p.index as usize] {
                    Some(number) => erased::stand_in(tcx, erased::WORDS, number, erased::is_copy(tcx, def, p.index)).into(),
                    None => for_call().into(),
                });
                tcx.type_of(def).instantiate(tcx, args)
            }
        };
        Ok(match picked.by {
            None => ty,
            Some(mutability) => Ty::new_ref(tcx, for_call(), ty, mutability),
        })
    }

    /// What the mark of a free function picks.
    pub(super) fn choice_of(&self, f: &ExposedFunction) -> Choice<'tcx> {
        f.with.first().and_then(|with| self.choice(f.item, with, &[]).ok()).unwrap_or_default()
    }

    /// How the wrappers name a type that a mark picks.
    pub(super) fn path_of(&self, ty: Ty<'tcx>) -> Option<String> {
        if let Some(object) = self.objects.get(&self.erased(ty)) {
            return Some(object.path.clone());
        }
        match ty.kind() {
            ty::Adt(adt, _) if self.tcx.is_lang_item(adt.did(), rustc_hir::LangItem::String) => Some("rt::string::String".into()),
            ty::Adt(adt, args) if args.is_empty() => self.paths.get(&adt.did()).cloned(),
            _ if ty.is_primitive() => Some(ty.to_string()),
            _ => None,
        }
    }

    /// Why the types of `with` are none for `item`, if they are the reason that it has no arguments.
    pub(super) fn why_not_with(&self, with: &With) -> String {
        let picked: Vec<_> = with.types.iter().map(|(name, picked)| format!("`{name}` cannot be `{picked}`")).collect();
        format!("{}: the bounds of `{}` do not hold then", picked.join(", and "), with.method)
    }
}

/// The type parameter of `item` with the name, or the one that is the type of the argument with the name.
fn parameter(tcx: TyCtxt<'_>, item: DefId, name: Symbol) -> Option<u32> {
    let own = &tcx.generics_of(item).own_params;
    let types = own.iter().filter(|p| matches!(p.kind, GenericParamDefKind::Type { .. }));
    if let Some(p) = types.clone().find(|p| p.name == name) {
        return Some(p.index);
    }
    let at = tcx.fn_arg_idents(item).iter().position(|of| of.is_some_and(|of| of.name == name))?;
    let ty = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs()[at];
    types.clone().find(|p| ty.walk().any(|part| part.as_type().is_some_and(|ty| ty.is_param(p.index)))).map(|p| p.index)
}
