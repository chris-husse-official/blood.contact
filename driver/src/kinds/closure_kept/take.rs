//! Which closures Rust may keep: those with a bound that lets them outlive the call or leave the thread, and those in a pointer
//! that owns them.

use super::{Copies, Kept};
use crate::erased::Parameter;
use crate::reasons;
use crate::subset::{Collector, Shape};
use crate::wrappers::takes;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, Ty};
use rustc_span::sym;

impl<'tcx> Collector<'_, 'tcx> {
    /// What Rust may do with the closure of a type parameter, by its bounds. `None`: it is lent.
    pub fn kept_by_bounds(
        &self,
        kind: ClosureKind,
        traits: &[DefId],
        has_lifetime: bool,
    ) -> Option<Kept> {
        let mut kept = has_lifetime.then(Kept::default);
        traits.iter().for_each(|item| self.keep(&mut kept, *item));
        if let Some(kept) = &mut kept {
            kept.copies = self.copies_by_bounds(traits);
            // Two of them can run at once if one of them can go to another thread. Those that change the state take turns.
            kept.sync |= kept.copies != Copies::None && kept.send && kind != ClosureKind::FnMut;
        }
        kept
    }

    /// How Rust can make more of a closure with these bounds.
    pub fn copies_by_bounds(&self, traits: &[DefId]) -> Copies {
        let has = |item| traits.iter().any(|of| self.tcx.is_lang_item(*of, item));
        match () {
            _ if has(LangItem::Copy) => Copies::Copied,
            _ if has(LangItem::Clone) => Copies::Cloned,
            _ => Copies::None,
        }
    }

    /// The same for a `dyn` with these auto traits, which the parameter takes as `ty`.
    pub fn kept_by_type(&self, ty: Ty<'tcx>, traits: impl Iterator<Item = DefId>) -> Option<Kept> {
        let is_lent = matches!(ty.kind(), ty::Ref(lifetime, ..) if !lifetime.is_static());
        let mut kept = (!is_lent).then(Kept::default);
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
            let made = elements.iter().enumerate().find(|(p, element)| element.is_made() && !element.is_apart && gets(*p));
            if let (Some(_), Some((_, element))) = (closure.kept, made) {
                return Err(reasons::kept_and_made(&element.name, name));
            }
        }
        Ok(())
    }
}
