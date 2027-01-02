//! Recognises a function that is polled, and says whether it can be asked more than once with the same arguments.

use crate::generic;
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, Ty, TypingEnv};
use rustc_span::DUMMY_SP;

/// How an argument is given once more.
#[derive(Clone)]
pub enum Again {
    Copied,
    /// It is a `&mut`.
    Lent,
    /// It is a `&mut` that may be absent.
    MaybeLent,
}

/// A function that is asked until it is ready.
#[derive(Clone)]
pub struct Polled {
    /// Where its `Context` stands.
    pub context: usize,
    /// For each of the other parameters.
    pub again: Vec<Again>,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// `signature` as Blood has it, without the `Context` and with what is in the `Poll`, if it has both. Its pins are still in it.
    /// The `Context` has no name in `names` any more.
    pub fn polled(
        &self,
        item: DefId,
        signature: FnSig<'tcx>,
        names: &mut Vec<String>,
    ) -> Result<Option<(FnSig<'tcx>, Polled)>, String> {
        let tcx = self.tcx;
        let is_context = |ty: &Ty<'tcx>| match *ty.kind() {
            ty::Ref(_, of, ty::Mutability::Mut) => of.ty_adt_def().is_some_and(|adt| tcx.is_lang_item(adt.did(), LangItem::Context)),
            _ => false,
        };
        let inputs = signature.inputs();
        let (Some(context), ty::Adt(adt, args)) = (inputs.iter().position(is_context), *signature.output().kind()) else {
            return Ok(None);
        };
        if !tcx.is_lang_item(adt.did(), LangItem::Poll) {
            return Ok(None);
        }
        names.remove(context);
        let mut types: Vec<_> = inputs.to_vec();
        let of_context = types.remove(context);
        let again: Result<Vec<_>, String> = types.iter().zip(&*names).map(|(ty, name)| self.again(item, *ty).ok_or_else(|| {
            format!("`{name}` is a `{ty}`, which Blood gives away once, and Rust asks for it until it is ready: take it by reference")
        })).collect();
        let again = again?;
        types.push(args.type_at(0));
        // Each time it is a borrow of its own, which is shorter than what any other lifetime says.
        for (i, ty) in types.iter().enumerate().chain([(usize::MAX, &of_context)]) {
            let Some(lifetime) = self.lent_anew(*ty) else { continue };
            let mut count = 0;
            types.iter().chain([&of_context]).for_each(|ty| tcx.for_each_free_region(ty, |of| count += usize::from(of == lifetime)));
            if count > 1 || !matches!(lifetime.kind(), ty::ReLateParam(_)) {
                let name = names.get(i).map_or("the context", |name| name);
                return Err(format!(
                    "it is asked until it is ready, each time with a new borrow of `{name}`, and something else has to live as long as that"
                ));
            }
        }
        let signature = FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature };
        Ok(Some((signature, Polled { context, again })))
    }

    fn again(&self, item: DefId, ty: Ty<'tcx>) -> Option<Again> {
        let copy = self.tcx.require_lang_item(LangItem::Copy, DUMMY_SP);
        if generic::implements(self.tcx, TypingEnv::non_body_analysis(self.tcx, item), copy, ty) {
            return Some(Again::Copied);
        }
        self.lent_anew(ty)?;
        let is_option = ty.ty_adt_def().is_some_and(|adt| self.is_option(adt));
        Some(if is_option { Again::MaybeLent } else { Again::Lent })
    }

    /// The lifetime of a `&mut`, which may be pinned or absent.
    fn lent_anew(&self, ty: Ty<'tcx>) -> Option<ty::Region<'tcx>> {
        match *ty.kind() {
            ty::Ref(lifetime, _, ty::Mutability::Mut) => Some(lifetime),
            ty::Adt(adt, args) if self.is_option(adt) || self.tcx.is_lang_item(adt.did(), LangItem::Pin) => {
                self.lent_anew(args.type_at(0))
            }
            _ => None,
        }
    }
}
