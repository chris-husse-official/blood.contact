//! Which closures Rust may keep: those with a bound that lets them outlive the call or leave the thread, and those in a pointer
//! that owns them.

use super::Kept;
use crate::erased::Parameter;
use crate::subset::{Collector, Shape};
use crate::wrappers::takes;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, Ty};
use rustc_span::{Symbol, sym};

impl<'tcx> Collector<'_, 'tcx> {
    /// What Rust may do with the closure of the type parameter `name`, by its bounds. `None`: it is lent.
    pub fn kept_by_bounds(
        &self,
        name: Symbol,
        kind: ClosureKind,
        traits: &[DefId],
        has_lifetime: bool,
    ) -> Result<Option<Kept>, String> {
        let mut kept = has_lifetime.then(Kept::default);
        traits.iter().for_each(|item| self.keep(&mut kept, *item));
        let has = |item| traits.iter().any(|of| self.tcx.is_lang_item(*of, item));
        if let Some(kept) = &mut kept {
            if has(LangItem::Copy) || has(LangItem::Clone) && kind != ClosureKind::Fn {
                return Err(format!(
                    "`{name}` is a closure that Rust may keep and copy, and Blood's state for one exists once: \
                     only a `Fn() + Clone` can share it"
                ));
            }
            kept.clone = has(LangItem::Clone);
            // Two of them can run at once if one of them can go to another thread.
            kept.sync |= kept.clone && kept.send;
        }
        Ok(kept)
    }

    /// The same for a `dyn` with these auto traits, which the parameter takes as `ty`.
    pub fn kept_by_type(&self, ty: Ty<'tcx>, traits: impl Iterator<Item = DefId>) -> Option<Kept> {
        let mut kept = (!ty.is_ref()).then(Kept::default);
        traits.for_each(|item| self.keep(&mut kept, item));
        kept
    }

    /// Notes what the auto trait `item` lets Rust do with a closure, if it is one about threads.
    fn keep(&self, kept: &mut Option<Kept>, item: DefId) {
        if self.tcx.is_diagnostic_item(sym::Send, item) {
            kept.get_or_insert_default().send = true;
        } else if self.tcx.is_lang_item(item, LangItem::Sync) {
            kept.get_or_insert_default().sync = true;
        }
    }

    /// The `dyn` closure that a pointer owns, and how such a pointer is made.
    pub fn behind_pointer(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, (&'static str, &'static str))> {
        // The allocator has no parameter of its own in a signature.
        let ty::Adt(adt, args) = *ty.kind() else { return None };
        let new = self.pointer(adt)?;
        let of = args.type_at(0);
        matches!(of.kind(), ty::Dynamic(..)).then_some((of, (new, ")")))
    }

    /// How a pointer that owns a closure is made.
    fn pointer(&self, adt: ty::AdtDef<'tcx>) -> Option<&'static str> {
        let is = |name| self.tcx.is_diagnostic_item(name, adt.did());
        if adt.is_box() {
            Some("rt::boxed::Box::new(")
        } else if is(sym::Arc) {
            Some("rt::sync::Arc::new(")
        } else if is(sym::Rc) {
            Some("rt::rc::Rc::new(")
        } else {
            None
        }
    }

    /// Refuses a closure that Rust may keep and give a value to that Rust makes: that could be at a time when nobody
    /// knows for which type of Blood it is, or while another function says so for its own.
    pub fn check_made(&self, parameters: &[(String, Shape)], elements: &[Parameter]) -> Result<(), String> {
        for (name, shape) in parameters {
            let Shape::Closure(closure) = shape else { continue };
            let gets = |p| closure.parameters.iter().any(|given| takes(&given.shape, p));
            let made = elements.iter().enumerate().find(|(p, element)| element.is_made() && gets(*p));
            if let (Some(_), Some((_, element))) = (closure.kept, made) {
                return Err(format!(
                    "Rust can make values of the type `{}`, and may keep the closure `{name}`, which gets some: \
                     then nobody would know for which type of Blood one is made. Write a function for one type",
                    element.name
                ));
            }
        }
        Ok(())
    }
}
