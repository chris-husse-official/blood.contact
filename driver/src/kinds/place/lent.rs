//! A `&mut` of data that Rust lends, as `fn size(&mut self) -> &mut u64` does: `Rust.U64Place` in Blood.
//!
//! Blood has such data as a copy, and what changes a copy changes nothing in Rust. So the driver writes a struct around the borrow
//! into the crate, and a function that gives the borrow gives the struct instead: an object that borrows, like any other. Its
//! functions read the value, put another one there, or let a closure change it: see [`crate::given`]. All but `get` use it up, so
//! what was read before is not looked at after a change.
//!
//! A `&mut` of an object has `T.Mut`, and one of a value of Blood `Rust.Place<T>`, which need no struct.

use crate::borrows;
use crate::erased;
use crate::generic;
use crate::given::{Around, Lent, Writer};
use crate::marks::ExposedType;
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_middle::ty::{self, Mutability, Ty, TypingEnv};
use rustc_span::DUMMY_SP;

impl<'tcx> Collector<'_, 'tcx> {
    /// What is behind the `&mut` that is the type `ty`, if Blood has it as data that it can read, and as nothing that it can change.
    fn lent_data(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        let ty::Ref(lifetime, to, Mutability::Mut) = *ty.kind() else { return None };
        let has_values = || to.walk().filter_map(|part| part.as_type()).any(|part| erased::parameter(tcx, part).is_some());
        if to.is_unit() || to.is_slice() || to.is_str() || !borrows::lifetimes(tcx, to).is_empty() || has_values() {
            return None;
        }
        if self.is_copied_object(to) {
            return Some(to);
        }
        let is_data = self.plain(to).is_some_and(|shape| !shape.has_loose_parts()) || self.data_type(to).is_ok_and(|data| !data.moves());
        // What changes a copy of a parameter and is put back says the same as the change.
        let can_cross = || self.result(Ty::new_imm_ref(tcx, lifetime, to)).is_ok() && self.parameter(to).is_ok() && self.parameter(ty).is_ok();
        (is_data && self.result(ty).is_err() && can_cross()).then_some(to)
    }

    /// Whether it is an object that is `Copy`, of which Blood has the bytes. Nothing is known of the objects yet when the types get
    /// their names, so this asks the type.
    fn is_copied_object(&self, ty: Ty<'tcx>) -> bool {
        let tcx = self.tcx;
        let copy = tcx.require_lang_item(LangItem::Copy, DUMMY_SP);
        let is_object = |t: &ExposedType| t.elements.is_empty() && t.pointer.is_none() && !t.has_owner;
        self.exposed_with(ty).is_some_and(|(t, _)| is_object(t))
            && self.plain(ty).is_none()
            && generic::implements(tcx, TypingEnv::fully_monomorphized(), copy, ty)
    }

    /// Notes the struct for it, if `ty` needs one that is not there.
    pub fn name_place(&self, ty: Ty<'tcx>) {
        let Some(to) = self.lent_data(ty).filter(|_| self.as_place(ty).is_none()) else { return };
        let Some(of) = Writer::new(self, Vec::new(), &[]).source(to) else { return };
        // Blood changes a copy of what a closure gets as a `&mut`, if it gets that at all.
        let around = Around::Place { has_with: self.is_copied_object(to) || self.can_be_given(ty) };
        self.add_lent(format!("Rust.{}Place", self.words(to)), Lent { around, is_always_static: false, of });
    }

    /// The struct for the result `ty`, and its path.
    pub fn as_place(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, String)> {
        let ty::Ref(lifetime, _, Mutability::Mut) = *ty.kind() else { return None };
        self.lent_data(ty)?;
        let found = self.types.iter().find(|t| self.lent_by(t).is_some_and(|own| self.erased(own) == self.erased(ty)))?;
        Some((self.struct_type(found, &[lifetime]), self.paths[&found.named()].clone()))
    }
}
