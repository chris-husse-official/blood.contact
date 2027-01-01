//! The types with a mark: whether each can have one, and what it is then.

use super::{Collector, EXAMPLE, Plain, PlainKind, Shape};
use crate::kinds::data::Data;
use crate::marks::ExposedType;
use rustc_middle::ty::Ty;
use rustc_middle::ty::print::with_no_trimmed_paths;

impl<'tcx> Collector<'_, 'tcx> {
    /// What has to hold before [`Self::plain`] and [`Self::shape`] may look at the `i`-th exposed type.
    pub fn check_type(&self, i: usize) {
        let (tcx, t) = (self.tcx, &self.types[i]);
        let error = |message: &str| self.error(t.span, t.name.as_str(), message);
        if t.alias.is_none() && tcx.generics_of(t.item).requires_monomorphization(tcx) {
            error(&format!("is generic: give it its parameters, as in {EXAMPLE}"));
        } else if t.alias.is_some() && self.crosses_as_it_is(t.ty(tcx)) {
            error("needs no mark: such a value crosses to Blood as it is");
        }
        if !self.paths.contains_key(&t.named()) {
            error("cannot be named from the crate root: make its module public or re-export it");
        }
        for of in &t.traits {
            let name = tcx.item_name(*of);
            if !self.paths.contains_key(of) {
                error(&format!(
                    "gets methods of `{name}`, which cannot be named from the crate root: re-export the trait"
                ));
            } else if !self.has_trait(t, *of) {
                error(&format!("does not implement `{name}`, at least not for every lifetime"));
            }
        }
        for other in &self.types[..i] {
            if self.erased(other.ty(tcx)) == self.erased(t.ty(tcx)) {
                error(&format!("is already exposed as `{}`: Blood needs one name for it", other.name));
            } else if other.name == t.name {
                let path = tcx.def_path_str(other.item);
                let how = self.another_name(t).or(self.another_name(other)).unwrap_or("rename one".into());
                error(&format!("has the same name in Blood as `{path}`: {how}"));
            }
        }
    }

    /// How a type of another crate gets another name in Blood. `None` for one that the crate itself has named.
    pub fn another_name(&self, t: &ExposedType) -> Option<String> {
        let is_named_here = t.alias.is_some() || t.item.is_local();
        let path = with_no_trimmed_paths!(self.tcx.def_path_str(t.item));
        (!is_named_here)
            .then(|| format!("give one a name of its own, as in `#[blood::expose] pub use {path} as Other;`"))
    }

    /// Whether this is a text, a list, an `Option`, or an order between two values.
    pub fn crosses_as_it_is(&self, ty: Ty<'tcx>) -> bool {
        let named = |plain: &Plain| matches!(plain.kind, PlainKind::Struct(_) | PlainKind::Enum(_));
        ty.ty_adt_def().is_some_and(|adt| self.is_option(adt))
            || self.plain(ty).is_some_and(|shape| !matches!(shape, Shape::Plain(plain) if named(&plain)))
    }

    pub fn exposed_type(&mut self, t: &ExposedType) -> Option<Shape> {
        let ty = t.ty(self.tcx);
        self.scope = t.elements.clone();
        if let Some(plain) = self.plain(ty) {
            if !t.elements.is_empty() {
                self.error(
                    t.span,
                    t.name.as_str(),
                    "is plain data with a type parameter. Give it a private field, which makes it an object, or \
                     give the parameter a type",
                );
                return None;
            }
            if matches!(&plain, Shape::Plain(Plain { kind: PlainKind::Ordering, .. })) {
                self.error(t.span, t.name.as_str(), "needs no mark: Blood has this type");
                return None;
            }
            return Some(plain);
        }
        let not_data = match self.data_type(ty) {
            Ok(Data::Named(_)) => return Some(Shape::Definition(self.definition(ty))),
            Ok(_) if t.is_data => {
                self.error(t.span, t.name.as_str(), "needs no mark: such a value crosses to Blood as it is");
                return None;
            }
            // A list or a map with a mark of its own is one that stays in Rust.
            Ok(_) => None,
            Err(why) if t.is_data => {
                self.report_not_data(t, &why);
                return None;
            }
            Err(why) => Some(why),
        };
        self.exposed_object(t, not_data)
    }
}
