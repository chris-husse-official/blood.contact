//! Results that are an `impl Trait`, such as an `impl Iterator<Item = T>` or an `impl Fn(A) -> R`. What has no name goes into a
//! box that has one: a `pub type` for a `Box<dyn Trait>`, which is an object like any other.

use crate::borrows;
use crate::erased;
use crate::generic;
use crate::kinds::closure::bounds::Bounds;
use crate::subset::{Collector, NAMELESS, object_path};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, Ty, TyCtxt, TypingEnv};

/// What goes into a box: the result, or what an `Option` or a `Result` holds.
pub struct Boxed<'tcx> {
    /// The result with the box in it.
    pub output: Ty<'tcx>,
    /// What stands around the call.
    pub around: (String, String),
}

impl<'tcx> Boxed<'tcx> {
    /// `signature` with the box as its result.
    pub fn signature(&self, tcx: TyCtxt<'tcx>, signature: FnSig<'tcx>) -> FnSig<'tcx> {
        let types: Vec<_> = signature.inputs().iter().copied().chain([self.output]).collect();
        FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The result `output` of `item` with an `impl Trait` in it replaced by the box that has a name. `None`: there is none
    /// in it.
    pub fn boxed(
        &self,
        item: DefId,
        output: Ty<'tcx>,
        closures: &Bounds<'tcx>,
    ) -> Result<Option<Boxed<'tcx>>, String> {
        let tcx = self.tcx;
        let is_opaque = |ty: Ty<'tcx>| matches!(ty.kind(), ty::Alias(ty::Opaque, _));
        if is_opaque(output) {
            let Some((output, path)) = self.named_box(item, output, closures)? else { return Ok(None) };
            return Ok(Some(Boxed {
                output,
                around: ("rt::boxed::Box::new(".into(), format!(") as {path}")),
            }));
        }
        let ty::Adt(adt, args) = *output.kind() else { return Ok(None) };
        if !(self.is_option(adt) || self.is_result(adt)) || !is_opaque(args.type_at(0)) {
            return Ok(None);
        }
        let Some((some, path)) = self.named_box(item, args.type_at(0), closures)? else { return Ok(None) };
        let args = tcx.mk_args_from_iter([some.into()].into_iter().chain(args.iter().skip(1)));
        let around = ("(".into(), format!(").map(|value| rt::boxed::Box::new(value) as {path})"));
        Ok(Some(Boxed { output: Ty::new_adt(tcx, adt, args), around }))
    }

    /// The box for the `impl Trait` type `ty`, and its path. `None` if `ty` is a future, which has a way of its own.
    fn named_box(
        &self,
        item: DefId,
        ty: Ty<'tcx>,
        closures: &Bounds<'tcx>,
    ) -> Result<Option<(Ty<'tcx>, String)>, String> {
        let tcx = self.tcx;
        let ty::Alias(ty::Opaque, of) = *ty.kind() else { unreachable!("asked for one that is") };
        let bounds: Vec<ty::Clause<'tcx>> = tcx
            .item_bounds(of.def_id)
            .instantiate(tcx, of.args)
            .iter()
            .map(|b| plain(tcx, item, b))
            .collect();
        let is_future = |b: &ty::Clause<'tcx>| {
            b.as_trait_clause().is_some_and(|b| tcx.is_lang_item(b.def_id(), rustc_hir::LangItem::Future))
        };
        if bounds.iter().any(is_future) {
            return Ok(None);
        }
        // Whoever has the box does not see what is in it.
        for held in of.args.types().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type()) {
            if closures.is_lent(held) {
                return Err(format!(
                    "the result `{ty}` holds the closure `{held}`, which Blood lends for the call only: add `+ 'static` to \
                     its bounds, and Blood gives one away"
                ));
            }
            let of_value = match *held.kind() {
                // One that is written with serde.
                ty::Param(p) if !closures.has(p.index) => Some(p.name),
                _ => erased::parameter(tcx, held).map(|p| self.scope[p]),
            };
            if let Some(name) = of_value {
                return Err(format!(
                    "the result `{ty}` holds values of `{name}`, and its type does not say so: return the `Box<dyn ..>` \
                     itself, with the bounds that this needs"
                ));
            }
        }
        let mut lifetimes = borrows::lifetimes(tcx, ty);
        lifetimes.retain(|r| !r.is_static());
        lifetimes.sort_by_key(|r| format!("{r:?}"));
        lifetimes.dedup();
        let env = TypingEnv::non_body_analysis(tcx, item);
        let mut found: Vec<(usize, Ty<'tcx>, String)> = Vec::new();
        let mut why = None;
        for t in self.types.iter().filter(|t| t.elements.is_empty()) {
            let Some(alias) = t.alias else { continue };
            let is_box = |ty: Ty<'tcx>| ty.ty_adt_def().is_some_and(|adt| adt.is_box());
            if !is_box(t.ty(tcx)) {
                continue;
            }
            let count = tcx.generics_of(alias).count();
            let of_alias = ty::GenericArgs::for_item(tcx, alias, |_, _| {
                lifetimes.first().copied().unwrap_or(tcx.lifetimes.re_static).into()
            });
            let boxed = tcx.type_of(alias).instantiate(tcx, of_alias);
            let Some(held) = self.held(boxed) else { continue };
            let says = |bound: ty::PolyExistentialPredicate<'tcx>| match bound.skip_binder() {
                ty::ExistentialPredicate::AutoTrait(auto) => generic::implements(tcx, env, auto, ty),
                _ => bounds.contains(&plain(tcx, item, bound.with_self_ty(tcx, ty))),
            };
            if held.principal().is_none() || !held.iter().all(says) {
                continue;
            }
            match (lifetimes.len(), count) {
                (0, _) | (1, 1) => {
                    let path = object_path(&self.paths[&alias], count, &[]);
                    found.push((held.auto_traits().count(), boxed, path));
                }
                (1, _) => {
                    why.get_or_insert(format!(
                        "borrows, and `{}` holds nothing borrowed: `pub type Name<'a> = Box<dyn .. + 'a>;` does",
                        t.name
                    ));
                }
                _ => {
                    why.get_or_insert(
                        "borrows for more than one lifetime, and a box has one: give what it borrows the same, or say \
                         what it does not borrow with `use<..>`"
                            .into(),
                    );
                }
            }
        }
        // The one that can do most.
        if let Some((_, boxed, path)) = found.into_iter().rev().max_by_key(|(autos, ..)| *autos) {
            return Ok(Some((boxed, path)));
        }
        let shown = ty.to_string();
        let name = if lifetimes.is_empty() { ("", "") } else { ("<'a>", " + 'a") };
        let why = why.map_or(String::new(), |why| format!(". It {why}"));
        Err(format!(
            "the result `{shown}` {NAMELESS} `#[blood::expose] pub type Name{} = Box<{}{}>;`, and Rust's value goes into \
             such a box{why}",
            name.0,
            shown.replacen("impl ", "dyn ", 1),
            name.1,
        ))
    }
}

/// The bound with the types that it stands for, comparable to others.
fn plain<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, bound: ty::Clause<'tcx>) -> ty::Clause<'tcx> {
    let kind = tcx.anonymize_bound_vars(generic::normalized(tcx, item, bound).kind());
    ty::Upcast::upcast(kind, tcx)
}
