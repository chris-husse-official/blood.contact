//! Which types these are, and how one that is lent crosses.

use super::make;
use crate::kinds::data::{Added, Data, Foreign, Lent, Nested, Passed};
use crate::subset::{Collector, Shape};
use rustc_hir::LangItem;
use rustc_middle::ty::{self, Ty};
use rustc_span::{Symbol, sym};

impl<'tcx> Collector<'_, 'tcx> {
    /// One that owns its bytes, or a `Cow` of one, unless the crate says what it is.
    pub fn look_os_text(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Option<Data> {
        let owned = self.owned_of_os_cow(ty);
        let ty::Adt(adt, _) = *owned.unwrap_or(ty).kind() else { return None };
        if self.exposed_as(ty).is_some() || self.stand_in(ty).is_some() {
            return None;
        }
        let is = |name: Symbol| self.tcx.is_diagnostic_item(name, adt.did());
        let name = if is(sym::PathBuf) {
            "path"
        } else if is(sym::OsString) {
            "os_string"
        } else if is(sym::cstring_type) {
            "c_string"
        } else {
            return None;
        };
        // Of a `Cow` there is one, however long each lends.
        let (ty, source) = match owned.is_some() {
            true => (self.tcx.erase_and_anonymize_regions(ty), format!("rt::borrow::Cow<'_, {}>", make::borrowed(name))),
            false => (ty, self.source(ty)),
        };
        self.add_foreign(ty, Foreign::OsText { source, name }, added);
        Some(if name == "c_string" {
            Data::List { of: Box::new(Data::Scalar("u8")), flat: true }
        } else {
            Data::OsPath
        })
    }

    /// The type that owns what a `Path`, an `OsStr` or a `CStr` is, unless the crate says what one of the two is: then it is an
    /// object, which stays in Rust.
    pub fn owned_os_text(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let ty::Adt(adt, _) = *ty.kind() else { return None };
        let is = |name: Symbol| self.tcx.is_diagnostic_item(name, adt.did());
        let owned = if is(sym::Path) {
            sym::PathBuf
        } else if is(sym::OsStr) {
            sym::OsString
        } else if self.tcx.is_lang_item(adt.did(), LangItem::CStr) {
            sym::cstring_type
        } else {
            return None;
        };
        let owned = self.tcx.type_of(self.tcx.get_diagnostic_item(owned)?).instantiate_identity();
        let is_named = self.exposed_as(ty).is_some() || self.exposed_as(owned).is_some() || self.stand_in(owned).is_some();
        (!is_named).then_some(owned)
    }

    /// The type that owns what a `Cow` of one of these lends.
    pub fn owned_of_os_cow(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let ty::Adt(adt, args) = *ty.kind() else { return None };
        let is_cow = self.tcx.is_diagnostic_item(sym::Cow, adt.did()) && self.exposed_as(ty).is_none() && self.stand_in(ty).is_none();
        if is_cow { self.owned_os_text(args.type_at(1)) } else { None }
    }

    /// A `&Path` or the like, or an `Option` of one. Rust gets one that is made for the call, and Blood a copy.
    pub fn lent_os_text(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let (lent, passed) = match *ty.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => (args.type_at(0), Passed::AsOptionalDeref),
            _ => (ty, Passed::AsDeref),
        };
        let ty::Ref(_, to, mutability) = *lent.kind() else { return None };
        if mutability.is_mut() || self.exposed_as(lent).is_some() {
            return None;
        }
        let owned = self.owned_os_text(to)?;
        let owned = match passed {
            Passed::AsOptionalDeref => Ty::new_option(self.tcx, owned),
            _ => owned,
        };
        Some(self.nested(owned, self.data_type(owned).ok()?, passed))
    }

    /// The parameter `&[IoSlice]`: a list of lists of bytes, each of which the wrapper borrows from.
    pub fn io_slices(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let ty::Ref(_, list, mutability) = *ty.kind() else { return None };
        let ty::Slice(of) = *list.kind() else { return None };
        let ty::Adt(adt, _) = *of.kind() else { return None };
        if mutability.is_mut() || !self.is_at(adt, ["std", "io", "IoSlice"]) || self.exposed_as(of).is_some() {
            return None;
        }
        let bytes = Data::List { of: Box::new(Data::Scalar("u8")), flat: true };
        Some(Shape::Nested(Nested {
            data: Data::List { of: Box::new(bytes), flat: false },
            source: "rt::vec::Vec<rt::vec::Vec<u8>>".into(),
            passed: Passed::AsLent(Lent::List),
            is_deep: false,
        }))
    }
}
