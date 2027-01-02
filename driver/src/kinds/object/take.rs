//! Types that stay what they are, in storage that Blood owns. Such a type has a name of its own in Blood, so each needs a
//! mark. An object may be a parameter and a result, by value and behind a `&` or a `&mut` (as a result only if it is not
//! `Copy`), and a part of a result. No data holds one.

use crate::erased::{self, Needs};
use crate::generic;
use crate::kinds::data::NotData;
use crate::kinds::object::listed;
use crate::kinds::own_trait::OwnTrait;
use crate::marks::{ExposedType, Pointer};
use crate::reasons;
use crate::subset::{Collector, Function, Object, Refusal, Shape, Skipped, object_path};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, TypingEnv};
use rustc_span::{DUMMY_SP, Symbol, sym};
use std::borrow::Cow;
use std::collections::BTreeSet;

impl<'tcx> Collector<'_, 'tcx> {
    /// The type `t` as an object. `not_data` says why it is no data, if it is none.
    pub fn exposed_object(&mut self, t: &ExposedType, not_data: Option<NotData<'tcx>>) -> Option<Shape> {
        let tcx = self.tcx;
        // No number of Rust's has a trait that Blood implements.
        let needs = self.elements.get(&t.name);
        let has_trait: Vec<bool> = (0..t.elements.len()).map(|p| needs.is_some_and(|needs| needs.contains(&(p, erased::OWN_IMPL)))).collect();
        let env_for = |of_values: &[usize]| match has_trait.contains(&true) {
            true => generic::for_layout(tcx, |p| of_values.get(p).copied().unwrap_or(erased::WORDS)),
            false => TypingEnv::fully_monomorphized(),
        };
        let env = env_for(&[]);
        let ty = t.ty(tcx);
        let refuse = |this: &Self, message: &str| {
            this.error(t.span, t.name.as_str(), message);
            None
        };
        let has = |trait_| generic::implements(tcx, generic::env_of(tcx, t), trait_, ty);
        let send = has(tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library"));
        let sync = has(tcx.require_lang_item(LangItem::Sync, DUMMY_SP));
        // Those of a type that is not generic are its parameters, too.
        let lifetimes = tcx.generics_of(t.named()).count() - t.elements.len();
        let ty = self.erased(ty);
        if !ty.is_sized(tcx, env) {
            return refuse(self, "has no fixed size, so Blood cannot store it");
        }
        let (mut size, mut align) = (0, 1);
        let mut layouts = BTreeSet::new();
        let sizes = has_trait.iter().map(|has| if *has { erased::SIZES.to_vec() } else { [&self.exact[..], &erased::SIZES].concat() });
        for of_values in erased::choices(&sizes.collect::<Vec<_>>()) {
            let ty = self.erased(t.sized(tcx, |p| of_values[p]));
            match tcx.layout_of(env_for(&of_values).as_query_input(ty)) {
                Ok(layout) => {
                    layouts.insert((layout.size, layout.align.abi));
                    size = size.max(layout.size.bytes());
                    align = align.max(layout.align.abi.bytes());
                }
                Err(e) => return refuse(self, &format!("has no layout: {e}")),
            }
        }
        // Rust may copy it, and it holds no value of Blood: only what it is called by has a type parameter. One with values in
        // it is as large as these are, has one owner in Blood, and `duplicate`. So has one that borrows and has a type
        // parameter: of a copy, Blood could not have the methods that lend from `&self`. A `&T` of it has none of these.
        let plain = t.elements.is_empty() || t.pointer == Some(Pointer::Ref);
        let may_copy = has(tcx.require_lang_item(LangItem::Copy, DUMMY_SP));
        if t.has_owner && !may_copy {
            return refuse(self, "needs no `one_owner`: Rust cannot copy it either");
        }
        let is_copy = may_copy && !t.has_owner && (plain || (lifetimes == 0 && layouts.len() == 1));
        let mut drop_symbol = None;
        if !is_copy {
            match self.symbol(&format!("{}__drop", t.name), t.name.to_string(), t.span) {
                Ok(symbol) => drop_symbol = Some(symbol),
                Err(why) => return refuse(self, &reasons::no_type_by_that_name(why)),
            }
        }
        let own: Vec<usize> = (0..t.elements.len()).collect();
        let (name, path) = (t.name.to_string(), object_path(&self.paths[&t.named()], lifetimes, &own));
        let elements = erased::named(&t.elements, self.elements.get(&t.name).unwrap_or(&Needs::new()));
        let of = t.elements.iter().map(Symbol::to_string).collect();
        let object = Object { name, path, size, align, lifetimes, drop_symbol, send, sync, elements, of };
        self.objects.insert(ty, object.clone());
        // Whoever reads the type would think that Blood sees the fields, too.
        if let (Some(why), ty::Adt(adt, _)) = (not_data, ty.kind())
            && !adt.is_union()
            && adt.all_fields().any(|field| adt.is_enum() || field.vis.is_public())
        {
            let has_methods = self.has_open_fields(t);
            let said = if has_methods { "with methods for its public fields" } else { "and Blood does not see its fields" };
            let mut reason = format!("is an object, {said}: it {}", self.blame(&why));
            if self.import.is_some() {
                reason = erased::readable(reason, &t.elements);
            // One that borrows or has a type parameter cannot be anything else.
            } else if !has_methods || lifetimes == 0 && t.elements.is_empty() {
                let mut note = tcx.dcx().struct_span_note(t.span, format!("`{}` {reason}", t.name));
                note.note("if Blood should see them, all have to be public data that Rust can copy");
                note.emit();
            }
            if !has_methods {
                self.skipped.push(Skipped::new(t.name.to_string(), reason));
            }
        }
        Some(Shape::Object(object))
    }

    /// Whether a consumer crate has a path to the type, or can get one. An import knows more about one that has none: see
    /// [`Self::how_to_expose`].
    pub fn is_nameable(&self, adt: AdtDef<'tcx>) -> bool {
        self.import.is_some() || adt.did().is_local() || self.tcx.visible_parent_map(()).contains_key(&adt.did())
    }

    /// What to do about a type that is not there. An import says why it is not.
    pub fn how_to_expose(&self, item: DefId) -> Cow<'static, str> {
        match self.import {
            Some(context) => context.why_missing(self.tcx, item),
            None if item.is_local() => "is not visible to Blood: mark it `#[blood::visible]`".into(),
            None => "is not exposed to Blood: re-export it with `#[blood::expose] pub use`".into(),
        }
    }

    /// Whether an import does without this type, whatever its parameters are.
    fn is_missing(&self, item: DefId) -> bool {
        self.import.is_some_and(|context| context.is_missing(self.tcx, item))
    }

    /// Whether it is a `dyn Fn` that has a type parameter in its signature.
    pub fn is_closure_of_values(&self, ty: Ty<'tcx>) -> bool {
        let ty::Dynamic(bounds, _) = ty.kind() else { return false };
        bounds.principal().is_some_and(|bound| self.tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some())
            && ty
                .walk()
                .any(|part| part.as_type().is_some_and(|ty| erased::parameter(self.tcx, ty).is_some()))
    }
}

/// Why the type with these arguments does not cross without a name of its own.
pub fn unnamed<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    args: GenericArgsRef<'tcx>,
    NotData { ty: part, why, .. }: NotData<'tcx>,
) -> Refusal<'tcx> {
    let erased = c.erased(ty);
    if let Some(t) = c.types.iter().find(|t| erased::differs_in_copy(c.tcx, t, erased)) {
        return Refusal::of(ty, reasons::other_copies(t.name.as_str()));
    }
    let holds = if part != ty {
        format!("holds a `{part}`, which ")
    } else if why == reasons::packed() {
        String::new()
    } else if args.types().next().is_some_and(|of| c.is_closure_of_values(of)) {
        return Refusal::of(ty, reasons::closure_of_values());
    } else if let Some(adt) = ty.ty_adt_def().filter(|adt| c.is_missing(adt.did())) {
        return Refusal::of(ty, c.how_to_expose(adt.did()));
    } else {
        return Refusal::of(ty, reasons::no_name());
    };
    Refusal::of(ty, reasons::no_data_and_no_name(&holds, &why))
}

/// Why the type, which has no arguments, does not cross without a mark.
pub fn unmarked<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, adt: AdtDef<'tcx>) -> Refusal<'tcx> {
    if adt.did().is_local() || c.is_nameable(adt) {
        Refusal::of(ty, c.how_to_expose(adt.did()))
    } else {
        Refusal::of(ty, reasons::private_type())
    }
}

/// Gives each `&mut self` method of an object that Rust lends as `&mut` a second wrapper: Blood calls that by where the
/// object is. Any other parameter that is such a `&mut` is where the object is, too.
pub fn set_lent_symbols(c: &Collector<'_, '_>, functions: &mut [Function], own_traits: &[OwnTrait]) {
    let lent: BTreeSet<_> = functions
        .iter()
        .flat_map(Function::handed)
        .chain(own_traits.iter().flat_map(OwnTrait::handed))
        .flat_map(|s| listed::lent_mut(s).into_iter().map(|object| object.name.clone()))
        .collect();
    for f in functions {
        let parameters = f.parameters.iter().enumerate();
        let by_place = parameters.filter(|(i, (name, shape))| {
            (*i > 0 || name != "self") && shape.lent_mut().is_some_and(|object| lent.contains(&object.name))
        });
        f.by_place = by_place.map(|(i, _)| i).collect();
        if let Some((name, Shape::Ref { mutable: true, to })) = f.parameters.first()
            && let ("self", Shape::Object(object)) = (name.as_str(), &**to)
            && lent.contains(&object.name)
        {
            f.lent_symbol = Some(c.symbol_beside(f, "lent__"));
        }
    }
}
