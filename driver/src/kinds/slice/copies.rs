//! A list of borrows as a result, `Vec<&K>` or `Vec<(&str, u32)>`. Blood has no list of borrows, so it gets a copy of each:
//! the wrapper makes a `Vec<K>` of it. Then the result borrows nothing. The same holds for a slice of values that Blood cannot
//! read in place, as it has other bytes for them: `&[Range<usize>]`.
//!
//! An object is no such thing: a copy of one is another object.

use crate::erased::{self, Needs};
use crate::generic;
use crate::kinds::scalar::take::scalar;
use crate::subset::Collector;
use rustc_middle::ty::{self, Ty, Upcast};

impl<'tcx> Collector<'_, 'tcx> {
    /// The list `ty` without the borrows in it, and the expression that makes it of `value`, if it is a list of borrows.
    pub fn copied_list(&self, ty: Ty<'tcx>, value: &str) -> Option<(Ty<'tcx>, String)> {
        if let ty::Ref(_, list, mutability) = *ty.kind()
            && let ty::Slice(of) = *list.kind()
        {
            // A number is read in place, or not at all: `usize` has other bytes on some targets, and Blood's type is the same on all.
            let is_list = mutability.is_not()
                && scalar(of).is_none()
                && self.element(of).is_err()
                && self.data_type(of).is_ok_and(|data| data.is_fixed());
            return if is_list { Some((self.list_of(of)?, format!("({value}).to_vec()"))) } else { None };
        }
        let ty::Adt(adt, args) = *ty.kind() else { return None };
        if !self.is_vec(adt) {
            return None;
        }
        let (of, each) = self.copied(args.type_at(0), "item")?;
        Some((self.list_of(of)?, format!("({value}).into_iter().map(|item| {each}).collect::<rt::vec::Vec<_>>()")))
    }

    /// The same for what is in a list.
    pub fn copied(&self, ty: Ty<'tcx>, value: &str) -> Option<(Ty<'tcx>, String)> {
        let tcx = self.tcx;
        match *ty.kind() {
            ty::Ref(_, of, mutability) if mutability.is_not() => {
                let owned = match *of.kind() {
                    ty::Str => tcx.type_of(tcx.lang_items().string()?).instantiate_identity(),
                    ty::Slice(part) if self.is_copied(part) => self.list_of(part)?,
                    _ if self.is_copied(of) => of,
                    _ => self.owned_os_text(of)?,
                };
                Some((owned, format!("rt::borrow::ToOwned::to_owned({value})")))
            }
            ty::Tuple(parts) => {
                let all = parts.iter().enumerate().map(|(i, part)| {
                    let value = format!("{value}.{i}");
                    self.copied(part, &value).unwrap_or((part, value))
                });
                let (types, values): (Vec<_>, Vec<_>) = all.unzip();
                let values: String = values.iter().map(|value| format!("{value}, ")).collect();
                let is_other = !types.iter().copied().eq(parts.iter());
                is_other.then(|| (Ty::new_tup(tcx, &types), format!("({values})")))
            }
            _ => None,
        }
    }

    /// Whether a copy of the value behind a borrow is as good as the value.
    fn is_copied(&self, ty: Ty<'tcx>) -> bool {
        let tcx = self.tcx;
        if erased::parameter(tcx, ty).is_some() {
            return true;
        }
        let Some(clone) = tcx.lang_items().clone_trait() else { return false };
        let is_clone = || generic::holds(tcx, generic::without_bounds(tcx), ty::TraitRef::new(tcx, clone, [ty]));
        self.data_type(ty).is_ok_and(|data| !data.has_object()) && is_clone()
    }

    /// What a function that gives `output` needs of the values in it of which Blood gets copies.
    pub fn needs_of_copies(&self, output: Ty<'tcx>) -> Needs {
        let tcx = self.tcx;
        let Some(clone) = tcx.lang_items().clone_trait() else { return Needs::new() };
        let lists = output.walk().filter_map(|part| part.as_type()).filter(|ty| self.copied_list(*ty, "").is_some());
        let lent = lists.flat_map(|ty| ty.walk()).filter_map(|part| match *part.as_type()?.kind() {
            ty::Ref(_, of, _) => erased::parameter(tcx, of).map(|_| of),
            _ => None,
        });
        let bounds: Vec<ty::Clause<'tcx>> = lent.map(|of| ty::TraitRef::new(tcx, clone, [of]).upcast(tcx)).collect();
        erased::needs(tcx, &bounds).expect("a value of Blood can have it")
    }
}
