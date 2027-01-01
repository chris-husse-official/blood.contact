//! Types that stay what they are, in storage that Blood owns. Such a type has a name of its own in Blood, so each needs a
//! mark. An object may be a parameter and a result, by value and behind a `&` or a `&mut` (as a result only if it is not
//! `Copy`), and a part of a result. No data holds one.

use crate::erased::{self, Needs};
use crate::generic;
use crate::kinds::data::{self, NotData};
use crate::marks::{ExposedType, Pointer};
use crate::subset::{
    CLOSURE_OF_VALUES, Collector, Function, GENERIC, Object, Refusal, Shape, Skipped, object_path,
    other_copies,
};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, TypingEnv};
use rustc_span::{DUMMY_SP, Symbol, sym};
use std::collections::BTreeSet;

impl<'tcx> Collector<'_, 'tcx> {
    /// The type `t` as an object. `not_data` says why it is no data, if it is none.
    pub fn exposed_object(&mut self, t: &ExposedType, not_data: Option<NotData<'tcx>>) -> Option<Shape> {
        let (tcx, env) = (self.tcx, TypingEnv::fully_monomorphized());
        let ty = t.ty(tcx);
        let refuse = |this: &Self, message: &str| {
            this.error(t.span, t.name.as_str(), message);
            None
        };
        let has = |trait_| generic::implements(tcx, generic::env_of(tcx, t), trait_, ty);
        // Blood knows no type that is copied and has a type parameter of Rust: such a value has one owner there, and `clone`.
        // A borrow is none of these values.
        let is_copy = (t.elements.is_empty() || t.pointer == Some(Pointer::Ref))
            && has(tcx.require_lang_item(LangItem::Copy, DUMMY_SP));
        let send = has(tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library"));
        let sync = has(tcx.require_lang_item(LangItem::Sync, DUMMY_SP));
        // Those of a type that is not generic are its parameters, too.
        let lifetimes = tcx.generics_of(t.named()).count() - t.elements.len();
        let ty = self.erased(ty);
        if !ty.is_sized(tcx, env) {
            return refuse(self, "has no fixed size, so Blood cannot store it");
        }
        let (mut size, mut align) = (0, 1);
        for of_values in erased::sizes(&vec![true; t.elements.len()], &self.exact) {
            let ty = self.erased(t.sized(tcx, |p| of_values[p]));
            match tcx.layout_of(env.as_query_input(ty)) {
                Ok(layout) => {
                    size = size.max(layout.size.bytes());
                    align = align.max(layout.align.abi.bytes());
                }
                Err(e) => return refuse(self, &format!("has no layout: {e}")),
            }
        }
        let mut drop_symbol = None;
        if !is_copy {
            match self.symbol(&format!("{}__drop", t.name), t.name.to_string(), t.span) {
                Ok(symbol) => drop_symbol = Some(symbol),
                Err(why) => return refuse(self, &format!("cannot be exposed: {why}. Rename it")),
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
            && adt.all_fields().any(|field| adt.is_enum() || field.vis.is_public())
        {
            let reason = format!("is an object, and Blood does not see its fields: it {}", self.blame(&why));
            let mut note = tcx.dcx().struct_span_note(t.span, format!("`{}` {reason}", t.name));
            note.note("if Blood should see them, all have to be public data that Rust can copy");
            note.emit();
            self.skipped.push(Skipped { item: t.name.to_string(), reason });
        }
        Some(Shape::Object(object))
    }

    /// Whether a consumer crate has a path to the type, or can get one.
    pub fn is_nameable(&self, adt: AdtDef<'tcx>) -> bool {
        adt.did().is_local() || self.tcx.visible_parent_map(()).contains_key(&adt.did())
    }

    pub fn how_to_expose(&self, item: DefId) -> &'static str {
        if item.is_local() {
            "is not visible to Blood: mark it `#[blood::visible]`"
        } else {
            "is not exposed to Blood: re-export it with `#[blood::expose] pub use`"
        }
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
        return Refusal::of(ty, other_copies(t.name));
    }
    let holds = if part != ty {
        format!("holds a `{part}`, which ")
    } else if [data::maps::NO_HASHER, data::structs::PACKED].contains(&why) {
        String::new()
    } else if args.types().next().is_some_and(|of| c.is_closure_of_values(of)) {
        return Refusal::of(ty, CLOSURE_OF_VALUES);
    } else {
        return Refusal::of(ty, GENERIC);
    };
    let why = format!(
        "is no data: it {holds}{why}. As an object it needs a name: `#[blood::expose] \
         pub type`"
    );
    Refusal::of(ty, why)
}

/// Why the type, which has no arguments, does not cross without a mark.
pub fn unmarked<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, adt: AdtDef<'tcx>) -> Refusal<'tcx> {
    if adt.did().is_local() || c.is_nameable(adt) {
        Refusal::of(ty, c.how_to_expose(adt.did()))
    } else {
        Refusal::of(ty, "is private to its crate, so it cannot be exposed to Blood")
    }
}

/// Gives each `&mut self` method of an object that Rust lends as `&mut` a second wrapper: Blood calls that by where the
/// object is. `prefix` is what every symbol starts with.
pub fn set_lent_symbols(functions: &mut [Function], prefix: &str) {
    // No function or type has a name that starts with a digit, so none can have the symbols that are made here.
    let lent: BTreeSet<_> = functions
        .iter()
        .flat_map(Function::handed)
        .filter_map(|s| Some(s.lent_mut()?.name.clone()))
        .collect();
    for f in functions {
        if let Some((name, Shape::Ref { mutable: true, to })) = f.parameters.first()
            && let ("self", Shape::Object(object)) = (name.as_str(), &**to)
            && lent.contains(&object.name)
        {
            let item = f.symbol.strip_prefix(prefix).expect("every symbol starts with it");
            f.lent_symbol = Some(format!("{prefix}__0lent{item}"));
        }
    }
}
