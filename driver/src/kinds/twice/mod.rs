//! A parameter that is a borrow of a borrow, as `&&str`, and one that is a borrow of an `Option` of an object.
//!
//! Blood has one kind of borrow, and no `Option` in the place where Rust would look for one. So the parameter is described without
//! its first `&`: a `&&str` as the `&str`, a `&Option<&T>` as the `Option<&T>`, and a `&Option<Obj>` as an `Option<&Obj>`. The
//! wrapper puts the `&` back, around what it has on its own stack.
//!
//! That ends with the call, so nothing that the function gives back or keeps may be for the lifetime that is dropped here: it is one
//! that the caller chooses, and the signature has it nowhere else.

use crate::kinds::object::boxed::with_output;
use crate::subset::Collector;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, Mutability, Ty, TyCtxt, TypingEnv};

/// What the wrapper puts in front of an argument and behind it.
type Around = (usize, String, &'static str);

pub const RUNTIME: &str = "
    /// The `Option` that Rust would have, with the bytes of the object. They say the same in both places for as long as nobody
    /// changes them, and nothing ends here.
    fn whole<T>(of: rt::option::Option<&T>) -> rt::mem::ManuallyDrop<rt::option::Option<T>> {
        rt::mem::ManuallyDrop::new(of.map(|of| unsafe { rt::ptr::read(of) }))
    }
";

impl<'tcx> Collector<'_, 'tcx> {
    /// The signature without the `&`s that only the wrapper needs, and what puts each of them back.
    pub fn with_one_borrow(&self, item: DefId, signature: FnSig<'tcx>) -> (FnSig<'tcx>, Vec<Around>) {
        let tcx = self.tcx;
        let is_method = tcx.opt_associated_item(item).is_some_and(|item| item.is_method());
        // A future has all lifetimes of the parameters, and ends with the call as well. What it gives may be for one of them.
        let has_futures = tcx.lang_items().future_trait().is_some();
        let gives = has_futures.then(|| self.future_output(item, signature.output())).flatten();
        let seen = with_output(tcx, signature, gives.unwrap_or(signature.output()));
        let mut all = Vec::new();
        let inputs = signature.inputs().iter().enumerate().map(|(i, ty)| {
            if i == 0 && is_method {
                return *ty;
            }
            let (mut ty, mut before) = (*ty, String::new());
            while let Some(inner) = self.borrowed_twice(ty, seen) {
                ty = inner;
                before.push('&');
            }
            // Who takes a future to another thread would have to be able to take the object there.
            if let Some(some) = self.borrowed_option(ty, seen).filter(|_| gives.is_none()) {
                all.push((i, before + "&*whole(", ")"));
                return some;
            }
            if !before.is_empty() {
                all.push((i, before, ""));
            }
            ty
        });
        let types: Vec<_> = inputs.chain([signature.output()]).collect();
        (FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }, all)
    }

    /// What is behind the first `&` of `ty`, if that is a borrow as well, or an `Option` of one.
    fn borrowed_twice(&self, ty: Ty<'tcx>, signature: FnSig<'tcx>) -> Option<Ty<'tcx>> {
        let to = behind(self.tcx, ty, signature)?;
        let of = match *to.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => args.type_at(0),
            _ => to,
        };
        // A closure is made for the exact type of the parameter.
        let is_closure = |ty: Ty<'tcx>| match ty.kind() {
            ty::Dynamic(says, _) => says.principal_def_id().is_some_and(|of| self.tcx.fn_trait_kind_from_def_id(of).is_some()),
            _ => false,
        };
        matches!(*of.kind(), ty::Ref(_, to, Mutability::Not) if !is_closure(to)).then_some(to)
    }

    /// The `Option<&Obj>` for a `&Option<Obj>`. Not if somebody could change the object behind the `&`, which would be the copy.
    fn borrowed_option(&self, ty: Ty<'tcx>, signature: FnSig<'tcx>) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        let to = behind(tcx, ty, signature)?;
        let (ty::Ref(lifetime, ..), ty::Adt(option, args)) = (ty.kind(), *to.kind()) else { return None };
        let object = self.is_option(option).then(|| args.type_at(0))?;
        let has_owner = self.object(object).is_some_and(|object| object.drop_symbol.is_some());
        (has_owner && object.is_freeze(tcx, TypingEnv::fully_monomorphized()))
            .then(|| Ty::new_adt(tcx, option, tcx.mk_args(&[Ty::new_imm_ref(tcx, *lifetime, object).into()])))
    }
}

/// What is behind the `&` that `ty` is, if the borrow ends with the call.
fn behind<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, signature: FnSig<'tcx>) -> Option<Ty<'tcx>> {
    let ty::Ref(lifetime, to, Mutability::Not) = *ty.kind() else { return None };
    let mut count = 0;
    tcx.for_each_free_region(&signature, |other| count += usize::from(other == lifetime));
    (matches!(lifetime.kind(), ty::ReLateParam(_)) && count == 1).then_some(to)
}
