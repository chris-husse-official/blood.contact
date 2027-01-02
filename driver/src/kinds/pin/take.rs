//! Which pins of a signature cross as their pointer.

use super::make::Around;
use crate::generic;
use crate::marks::ExposedType;
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, Ty, TypingEnv};
use rustc_span::{DUMMY_SP, sym};

/// What the wrapper pins and unpins.
#[derive(Default)]
pub struct Pins {
    /// What stands around the arguments, by their numbers.
    pub arguments: Vec<(usize, Around)>,
    /// What stands around the call.
    pub result: Around,
}

/// Which way a value goes.
#[derive(Clone, Copy, PartialEq)]
enum To {
    Rust,
    Blood,
}

const MOVED: &str = "is not `Unpin`, and Blood moves what it has: `#[blood::expose] pub type` of a `Pin<Box<_>>` of it has such methods";

impl<'tcx> Collector<'_, 'tcx> {
    /// `signature` with the pointer for each `Pin` that the wrapper can make or open, and how it does. `names` are those of the
    /// parameters.
    pub fn without_pins(
        &self,
        item: DefId,
        signature: FnSig<'tcx>,
        names: &[String],
    ) -> Result<(FnSig<'tcx>, Pins), String> {
        let (mut types, mut pins) = (Vec::new(), Pins::default());
        for (i, ty) in signature.inputs().iter().enumerate() {
            let refused = |of| format!("`{}` has the type `{ty}`, and `{of}` {MOVED}", names[i]);
            let is_self = i == 0 && self.tcx.opt_associated_item(item).is_some_and(|item| item.is_method());
            let pointer = match self.behind_pin(item, *ty, To::Rust) {
                Ok(pointer) => pointer,
                Err(of) => Some(self.of_named_box(*ty).filter(|_| !is_self).ok_or_else(|| refused(of))?),
            };
            types.push(pointer.as_ref().map_or(*ty, |(ty, _)| *ty));
            pins.arguments.extend(pointer.map(|(_, around)| (i, around)));
        }
        let output = signature.output();
        let pointer = self.behind_pin(item, output, To::Blood);
        match pointer.map_err(|of| format!("the result has the type `{output}`, and `{of}` {MOVED}"))? {
            Some((ty, around)) => {
                types.push(ty);
                pins.result = around;
            }
            None => types.push(output),
        }
        Ok((FnSig { inputs_and_output: self.tcx.mk_type_list(&types), ..signature }, pins))
    }

    /// What is in a `Pin<Box<T>>`.
    pub fn in_pinned_box(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        match ty.kind() {
            ty::Adt(adt, args) if self.tcx.is_lang_item(adt.did(), LangItem::Pin) => args.type_at(0).boxed_ty(),
            _ => None,
        }
    }

    /// The borrow that the `self` of a method pins of what `owner`, a `Pin<Box<T>>` with a name, has in it, and what gives it. It is
    /// sound whatever `T` is: nobody moves what is in there.
    pub fn pin_of(&self, owner: &ExposedType, first: Ty<'tcx>) -> Option<(ty::Region<'tcx>, ty::Mutability, &'static str)> {
        let of = self.in_pinned_box(owner.ty(self.tcx))?;
        let ty::Adt(adt, args) = *first.kind() else { return None };
        if !self.tcx.is_lang_item(adt.did(), LangItem::Pin) {
            return None;
        }
        let ty::Ref(lifetime, to, mutability) = *args.type_at(0).kind() else { return None };
        let lend = if mutability.is_mut() { "rt::pin::Pin::as_mut" } else { "rt::pin::Pin::as_ref" };
        (self.erased(to) == self.erased(of)).then_some((lifetime, mutability, lend))
    }

    /// The same for the parameter `ty` of a function: a borrow of the `Pin<Box<T>>` with a name, if there is one, for a `Pin<&mut T>`.
    fn of_named_box(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, Around)> {
        let tcx = self.tcx;
        let ty::Adt(pin, args) = *ty.kind() else { return None };
        let ty::Ref(lifetime, to, mutability) = *args.type_at(0).kind() else { return None };
        let owner = Ty::new_adt(tcx, pin, tcx.mk_args(&[Ty::new_box(tcx, to).into()]));
        self.exposed_as(owner)?;
        let lend = Around::call(if mutability.is_mut() { "pin::Pin::as_mut" } else { "pin::Pin::as_ref" });
        Some((Ty::new_ref(tcx, lifetime, owner, mutability), lend))
    }

    /// The pointer that crosses for the pin `ty`, or for one in an `Option` or a `Result`. None if there is none, or if it crosses
    /// by its name. An error is the type that may not be moved.
    fn behind_pin(&self, item: DefId, ty: Ty<'tcx>, to: To) -> Result<Option<(Ty<'tcx>, Around)>, Ty<'tcx>> {
        let tcx = self.tcx;
        let ty::Adt(adt, args) = *ty.kind() else { return Ok(None) };
        if self.exposed_as(ty).is_some() {
            return Ok(None);
        }
        if self.is_option(adt) || to == To::Blood && tcx.is_diagnostic_item(sym::Result, adt.did()) {
            let Some((inner, around)) = self.behind_pin(item, args.type_at(0), to)? else { return Ok(None) };
            let args = args.iter().enumerate().map(|(i, arg)| if i == 0 { inner.into() } else { arg });
            return Ok(Some((Ty::new_adt(tcx, adt, tcx.mk_args_from_iter(args)), around.of_each())));
        }
        if !tcx.is_lang_item(adt.did(), LangItem::Pin) {
            return Ok(None);
        }
        let pointer = args.type_at(0);
        let can_move = |of| {
            let unpin = tcx.require_lang_item(LangItem::Unpin, DUMMY_SP);
            generic::implements(tcx, TypingEnv::non_body_analysis(tcx, item), unpin, of)
        };
        let around = match (pointer.kind(), to) {
            // Whoever has such a `&` may still move what is behind it, later.
            (ty::Ref(_, of, _), To::Rust) if !can_move(*of) => return Err(*of),
            (ty::Ref(..), To::Rust) => Around::call("pin::Pin::new"),
            (ty::Ref(_, _, ty::Mutability::Not), To::Blood) => Around::call("pin::Pin::get_ref"),
            (ty::Ref(_, of, ty::Mutability::Mut), To::Blood) if !can_move(*of) => return Err(*of),
            (ty::Ref(..), To::Blood) => Around::call("pin::Pin::into_inner"),
            _ => match (pointer.boxed_ty(), to) {
                // A trait object has a name or none. That the box has to be pinned is not what is missing.
                (Some(of), _) if matches!(of.kind(), ty::Dynamic(..)) => return Ok(None),
                // What goes into the box has been moved for the last time.
                (Some(_), To::Rust) => Around::call("boxed::Box::into_pin"),
                (Some(of), To::Blood) if can_move(of) => Around::call("pin::Pin::into_inner"),
                _ => return Ok(None),
            },
        };
        Ok(Some((pointer, around)))
    }
}
