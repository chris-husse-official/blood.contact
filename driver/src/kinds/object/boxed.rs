//! Results that are an `impl Trait`, such as an `impl Iterator<Item = T>` or an `impl Fn(A) -> R`, and functions that are
//! given as a pointer, and iterators whose type a crate keeps to itself, and lists of borrows, which are copied: see
//! [`crate::kinds::slice::copies`]. What has no name goes into a box that has one: a `pub type` for a `Box<dyn Trait>`, which is an object
//! like any other. If the crate has none that fits, the driver adds one: see [`crate::given`].

use crate::borrows;
use crate::erased;
use crate::generic;
use crate::kinds::closure::bounds::Bounds;
use crate::reasons;
use crate::subset::function::Asked;
use crate::subset::{Collector, object_path};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{
    self, ExistentialPredicate, ExistentialPredicateStableCmpExt, FnSig, Region, Ty, TyCtxt, TypingEnv,
};
use rustc_span::{DUMMY_SP, sym};

/// What goes into a box: the result, or what an `Option` or a `Result` holds.
pub struct Boxed<'tcx> {
    /// The result with the box in it.
    pub output: Ty<'tcx>,
    /// The same for each further lifetime that the value borrows for. The box has one, which is as short as the shortest.
    pub others: Vec<Ty<'tcx>>,
    /// What stands around the call.
    pub around: (String, String),
}

impl<'tcx> Boxed<'tcx> {
    /// `signature` with the box as its result.
    pub fn signature(&self, tcx: TyCtxt<'tcx>, signature: FnSig<'tcx>) -> FnSig<'tcx> {
        with_output(tcx, signature, self.output)
    }
}

pub fn with_output<'tcx>(tcx: TyCtxt<'tcx>, signature: FnSig<'tcx>, output: Ty<'tcx>) -> FnSig<'tcx> {
    let types: Vec<_> = signature.inputs().iter().copied().chain([output]).collect();
    FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
}

/// A box for a value, for each lifetime that the value has, and its path.
type Named<'tcx> = (Vec<Ty<'tcx>>, String);

/// What a `dyn` says, without its lifetime.
type Says<'tcx> = Vec<ty::PolyExistentialPredicate<'tcx>>;

impl<'tcx> Collector<'_, 'tcx> {
    /// The result of `signature` with each `impl Trait` in it replaced by the box that has a name, and each borrowed trait object and
    /// `&mut` of data by the struct that stands for it, also in what a future gives. `None`: there is none in it.
    pub fn boxed(
        &self,
        asked: &Asked<'_, 'tcx>,
        signature: FnSig<'tcx>,
        closures: &Bounds<'tcx>,
    ) -> Result<Option<Boxed<'tcx>>, String> {
        let tcx = self.tcx;
        let has_futures = tcx.lang_items().future_trait().is_some();
        let gives = has_futures.then(|| self.future_output(asked.item, signature.output())).flatten();
        let output = gives.unwrap_or(signature.output());
        let mut all: Vec<Named<'tcx>> = Vec::new();
        let (first, value) = self.with_boxes(output, "value".into(), &mut |ty| {
            let Some(named) = self.named_box(asked, ty, closures)? else { return Ok(None) };
            all.push(named.clone());
            Ok(Some((named.0[0], named.1)))
        })?;
        if first == output {
            return Ok(None);
        }
        let mut others = Vec::new();
        for (changed, (boxes, _)) in all.iter().enumerate() {
            for other in &boxes[1..] {
                let mut n = 0..;
                let (ty, _) = self.with_boxes(output, String::new(), &mut |_| {
                    let n = n.next().expect("there is no end of them");
                    Ok(Some((if n == changed { *other } else { all[n].0[0] }, String::new())))
                })?;
                others.push(ty);
            }
        }
        let call = if gives.is_some() {
            others.iter_mut().for_each(|ty| *ty = self.future_of(asked.item, signature.output(), *ty));
            // The call itself is not a part of the future.
            ("{ let future = ".into(), format!("; async move {{ let value = future.await; {value} }} }}"))
        } else {
            ("{ let value = ".into(), format!("; {value} }}"))
        };
        let first =
            if gives.is_some() { self.future_of(asked.item, signature.output(), first) } else { first };
        Ok(Some(Boxed { output: first, others, around: call }))
    }

    /// The type with what `boxed` gives for each value in it that has no name, and how `value` becomes one.
    fn with_boxes(
        &self,
        ty: Ty<'tcx>,
        value: String,
        boxed: &mut dyn FnMut(Ty<'tcx>) -> Result<Option<(Ty<'tcx>, String)>, String>,
    ) -> Result<(Ty<'tcx>, String), String> {
        let tcx = self.tcx;
        if let Some((new, path)) = self.as_struct(ty).or_else(|| self.as_place(ty)) {
            return Ok((new, format!("{path}({value})")));
        }
        match *ty.kind() {
            ty::Alias(ty::Opaque, _) | ty::FnPtr(..) => Ok(match boxed(ty)? {
                Some((new, path)) => (new, format!("rt::boxed::Box::new({value}) as {path}")),
                None => (ty, value),
            }),
            ty::Adt(adt, args) if self.is_option(adt) || self.is_result(adt) => {
                let some = args.type_at(0);
                let (new, inner) = self.with_boxes(some, "value".into(), boxed)?;
                if new == some {
                    return Ok((ty, value));
                }
                let args = tcx.mk_args_from_iter([new.into()].into_iter().chain(args.iter().skip(1)));
                Ok((Ty::new_adt(tcx, adt, args), format!("({value}).map(|value| {inner})")))
            }
            ty::Tuple(parts) => {
                let (mut new, mut inner) = (Vec::new(), String::new());
                for (i, part) in parts.iter().enumerate() {
                    let (part, value) = self.with_boxes(part, format!("parts.{i}"), boxed)?;
                    new.push(part);
                    inner += &format!("{value}, ");
                }
                if new.iter().copied().eq(parts.iter()) {
                    return Ok((ty, value));
                }
                Ok((Ty::new_tup(tcx, &new), format!("{{ let parts = {value}; ({inner}) }}")))
            }
            ty::Array(of, len) => {
                // One of borrows is a tuple, as it is for a closure: each part is a copy then, not the whole.
                let lends = of.walk().filter_map(|part| part.as_type()).any(|part| matches!(part.kind(), ty::Ref(..)));
                if lends && self.result(ty).is_ok() {
                    return Ok((ty, value));
                }
                let (new, inner) = self.with_boxes(of, "value".into(), boxed)?;
                if new == of {
                    return Ok((ty, value));
                }
                let ty = Ty::new_array_with_const_len(tcx, new, len);
                Ok((ty, format!("({value}).map(|value| {inner})")))
            }
            ty::Adt(adt, _) if !self.is_nameable(adt) && is_iterator(tcx, ty) => Ok(match boxed(ty)? {
                Some((new, path)) => (new, format!("rt::boxed::Box::new({value}) as {path}")),
                None => (ty, value),
            }),
            _ => Ok(self.copied_list(ty, &value).unwrap_or((ty, value))),
        }
    }

    /// Some future that gives `output`, and that may go to other threads if `future` may.
    fn future_of(&self, item: DefId, future: Ty<'tcx>, output: Ty<'tcx>) -> Ty<'tcx> {
        let tcx = self.tcx;
        let of = tcx.require_lang_item(LangItem::Future, DUMMY_SP);
        let gives = tcx.require_lang_item(LangItem::FutureOutput, DUMMY_SP);
        let send = tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library");
        let none = ty::GenericArgs::empty();
        let mut says = vec![
            ExistentialPredicate::Trait(ty::ExistentialTraitRef::new_from_args(tcx, of, none)),
            ExistentialPredicate::Projection(ty::ExistentialProjection::new_from_args(
                tcx,
                gives,
                none,
                output.into(),
            )),
        ];
        if generic::implements(tcx, TypingEnv::non_body_analysis(tcx, item), send, future) {
            says.push(ExistentialPredicate::AutoTrait(send));
        }
        let lifetime = borrows::lifetimes(tcx, future).first().copied().unwrap_or(tcx.lifetimes.re_static);
        let boxed = boxed_as(tcx, &says.into_iter().map(ty::Binder::dummy).collect(), lifetime);
        let pin = tcx.adt_def(tcx.require_lang_item(LangItem::Pin, DUMMY_SP));
        Ty::new_adt(tcx, pin, tcx.mk_args(&[boxed.into()]))
    }

    /// The types in a result that may need a name: see [`crate::given`].
    pub fn parts_of_result(&self, ty: Ty<'tcx>) -> Vec<Ty<'tcx>> {
        match *ty.kind() {
            ty::Adt(adt, args) if self.is_option(adt) || self.is_result(adt) => {
                self.parts_of_result(args.type_at(0))
            }
            ty::Tuple(parts) => parts.iter().flat_map(|part| self.parts_of_result(part)).collect(),
            ty::Array(of, _) => self.parts_of_result(of),
            _ => vec![ty],
        }
    }

    /// The box for the type `ty`, which has no name. `None` if `ty` is a future, which has a way of its own.
    fn named_box(
        &self,
        asked: &Asked<'_, 'tcx>,
        ty: Ty<'tcx>,
        closures: &Bounds<'tcx>,
    ) -> Result<Option<Named<'tcx>>, String> {
        let (tcx, item) = (self.tcx, asked.item);
        let bounds = match *ty.kind() {
            ty::Alias(ty::Opaque, of) => {
                let bounds = tcx.item_bounds(of.def_id).instantiate(tcx, of.args);
                bounds.iter().map(|b| plain(tcx, item, b)).collect()
            }
            ty::FnPtr(..) => bounds_of_pointer(tcx, ty)?,
            _ => bounds_of_iterator(tcx, item, ty),
        };
        let is_future = |b: &ty::Clause<'tcx>| {
            b.as_trait_clause().is_some_and(|b| tcx.is_lang_item(b.def_id(), LangItem::Future))
        };
        if bounds.iter().any(is_future) {
            return Ok(None);
        }
        let parts = || ty.walk().filter_map(|part| part.as_type());
        for held in parts() {
            if closures.is_lent(held) {
                let why = format!(
                    "the result `{ty}` holds the closure `{held}`, which Blood lends for the call only: add `+ 'static` to \
                     its bounds, and Blood gives one away"
                );
                return Err(reasons::advised(&why).into());
            }
            // One that is written with serde, which Rust has for the call only. Any other may be in there, though the type does not
            // say so: Blood lets only values be one that borrow nothing and that other threads can have.
            if let ty::Param(p) = *held.kind()
                && !closures.has(p.index)
            {
                return Err(reasons::advised(&holds_values(ty, p.name.as_str())).into());
            }
        }
        let mut lifetimes = borrows::lifetimes(tcx, ty);
        lifetimes.retain(|r| !r.is_static());
        lifetimes.sort_by_key(|r| format!("{r:?}"));
        lifetimes.dedup();
        let (named, why) = self.box_of_crate(item, ty, &bounds, &lifetimes);
        if let Some(named) = named
            && parts().all(|part| erased::parameter(tcx, part).is_none())
        {
            return Ok(Some(named));
        }
        // What the value is, in as many ways as there are: the first with a name is the one that can do most.
        let mut first = None;
        for says in self.says_of(item, ty, &bounds) {
            let of = |lifetime| boxed_as(tcx, &says, lifetime);
            let all: Vec<_> = match lifetimes.is_empty() {
                true => vec![of(tcx.lifetimes.re_static)],
                false => lifetimes.iter().map(|lifetime| of(*lifetime)).collect(),
            };
            let all = if all.len() > 1 { self.for_one_lifetime(all, &lifetimes)? } else { all };
            if let Some((t, of)) = self.exposed_with(all[0]) {
                let count = tcx.generics_of(t.named()).count() - t.elements.len();
                // One that holds nothing borrowed. The crate's own stays so, and there are others that say the same.
                if count == 0 && !lifetimes.is_empty() {
                    if t.is_given {
                        first = Some(all[0]);
                        break;
                    }
                    continue;
                }
                return Ok(Some((all, object_path(&self.paths[&t.named()], count, &of))));
            }
            first.get_or_insert(all[0]);
        }
        if let Some(wanted) = first {
            self.give_name(asked, wanted);
        }
        let shown = ty.to_string();
        let name = if lifetimes.is_empty() { ("", "") } else { ("<'a>", " + 'a") };
        let why = why.map_or(String::new(), |why| format!(". It {why}"));
        let alias = format!("pub type Name{} = Box<{}{}>;", name.0, shown.replacen("impl ", "dyn ", 1), name.1);
        Err(reasons::result_without_a_box(&shown, &alias, &why))
    }

    /// A box that the crate has named itself, or why one is none for this value.
    fn box_of_crate(
        &self,
        item: DefId,
        ty: Ty<'tcx>,
        bounds: &[ty::Clause<'tcx>],
        lifetimes: &[Region<'tcx>],
    ) -> (Option<Named<'tcx>>, Option<String>) {
        let tcx = self.tcx;
        let env = TypingEnv::non_body_analysis(tcx, item);
        let mut found: Vec<(usize, Ty<'tcx>, String)> = Vec::new();
        let mut why = None;
        for t in self.types.iter().filter(|t| t.elements.is_empty() && !t.is_given) {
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
                ExistentialPredicate::AutoTrait(auto) => generic::implements(tcx, env, auto, ty),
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
                    why.get_or_insert(reasons::box_holds_nothing_borrowed(t.name));
                }
                // One of these is for the shortest: see `for_one_lifetime`.
                _ => {}
            }
        }
        // The one that can do most.
        let found = found.into_iter().rev().max_by_key(|(autos, ..)| *autos);
        (found.map(|(_, boxed, path)| (vec![boxed], path)), why)
    }

    /// What a `dyn` for the value can say, the most first: one of the traits that the function promises, and what threads
    /// may do with it.
    pub fn says_of(&self, item: DefId, ty: Ty<'tcx>, bounds: &[ty::Clause<'tcx>]) -> Vec<Says<'tcx>> {
        let tcx = self.tcx;
        let env = TypingEnv::non_body_analysis(tcx, item);
        let autos = [
            tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library"),
            tcx.require_lang_item(LangItem::Sync, DUMMY_SP),
        ];
        let autos: Vec<_> =
            autos.into_iter().filter(|auto| generic::implements(tcx, env, *auto, ty)).collect();
        let traits = bounds.iter().filter_map(|b| b.as_trait_clause()).filter(|b| {
            let of = b.def_id();
            !tcx.trait_is_auto(of)
                && ![LangItem::Sized, LangItem::MetaSized, LangItem::PointeeSized]
                    .iter()
                    .any(|item| tcx.is_lang_item(of, *item))
                && tcx.is_dyn_compatible(of)
        });
        let mut found = Vec::new();
        for of in traits {
            let principal = of.map_bound(|of| {
                ExistentialPredicate::Trait(ty::ExistentialTraitRef::erase_self_ty(tcx, of.trait_ref))
            });
            let above: Vec<DefId> = rustc_type_ir::elaborate::supertrait_def_ids(tcx, of.def_id()).collect();
            let gives = bounds
                .iter()
                .filter_map(|b| b.as_projection_clause())
                .filter(|b| above.contains(&tcx.parent(b.item_def_id())));
            let gives = gives.map(|b| {
                b.map_bound(|b| {
                    ExistentialPredicate::Projection(ty::ExistentialProjection::erase_self_ty(tcx, b))
                })
            });
            let says: Vec<_> = [principal].into_iter().chain(gives).collect();
            let unpin = tcx.require_lang_item(LangItem::Unpin, DUMMY_SP);
            let and_unpin = generic::implements(tcx, env, unpin, ty)
                .then(|| autos.iter().copied().chain([unpin]).collect::<Vec<_>>());
            let others = [&autos[..autos.len().min(1)], &[]];
            for most in [&autos[..]].into_iter().chain(and_unpin.as_deref()).chain(others) {
                let autos = most.iter().map(|auto| ty::Binder::dummy(ExistentialPredicate::AutoTrait(*auto)));
                let says: Says<'tcx> = says.iter().copied().chain(autos).collect();
                if !found.contains(&says) {
                    found.push(says);
                }
            }
        }
        found
    }

    /// For a value that borrows for several lifetimes: the box for each alone. What it gives for a longer one it may give for
    /// the shortest, unless somebody could put something shorter there.
    fn for_one_lifetime(
        &self,
        all: Vec<Ty<'tcx>>,
        lifetimes: &[Region<'tcx>],
    ) -> Result<Vec<Ty<'tcx>>, String> {
        let tcx = self.tcx;
        let held = self.held(all[0]).expect("a box of a `dyn`");
        let can_shrink = |lifetime: Region<'tcx>| {
            held.iter().all(|says| match says.skip_binder() {
                ExistentialPredicate::Trait(of) => {
                    of.args.types().all(|ty| !borrows::lifetimes(tcx, ty).contains(&lifetime))
                        && of.args.regions().all(|r| r != lifetime)
                }
                ExistentialPredicate::Projection(of) => {
                    of.term.as_type().is_some_and(|ty| borrows::is_covariant(tcx, ty, lifetime))
                }
                ExistentialPredicate::AutoTrait(_) => true,
            })
        };
        if !lifetimes.iter().all(|lifetime| can_shrink(*lifetime)) {
            let why = "its result borrows for more than one lifetime, and a box has one: give what it borrows the same, or \
                       say what it does not borrow with `use<..>`";
            return Err(reasons::advised(why).into());
        }
        let one = |ty: Ty<'tcx>, shortest: Region<'tcx>| {
            ty::fold_regions(tcx, ty, |r, _| if lifetimes.contains(&r) { shortest } else { r })
        };
        Ok(all.into_iter().zip(lifetimes).map(|(ty, shortest)| one(ty, *shortest)).collect())
    }
}

fn holds_values(ty: Ty<'_>, name: &str) -> String {
    format!(
        "the result `{ty}` holds values of `{name}`, and its type does not say so: return the `Box<dyn ..>` \
         itself, with the bounds that this needs"
    )
}

/// `Box<dyn says + lifetime>`
pub fn boxed_as<'tcx>(tcx: TyCtxt<'tcx>, says: &Says<'tcx>, lifetime: Region<'tcx>) -> Ty<'tcx> {
    let mut says = says.clone();
    says.sort_by(|a, b| a.skip_binder().stable_cmp(tcx, &b.skip_binder()));
    says.dedup();
    Ty::new_box(tcx, Ty::new_dynamic(tcx, tcx.mk_poly_existential_predicates(&says), lifetime))
}

/// What a pointer to a function is: an `Fn(A) -> R`.
fn bounds_of_pointer<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Result<Vec<ty::Clause<'tcx>>, String> {
    let signature = ty.fn_sig(tcx);
    if signature.safety().is_unsafe()
        || signature.abi() != rustc_abi::ExternAbi::Rust
        || signature.c_variadic()
    {
        return Err(format!(
            "the result `{ty}` is a pointer to a function that is not safe to call, or not one of Rust's"
        ));
    }
    let of = |item| tcx.require_lang_item(item, DUMMY_SP);
    let gets = signature.map_bound(|of| Ty::new_tup(tcx, of.inputs()));
    let call = gets.map_bound(|gets| {
        ty::ClauseKind::Trait(ty::TraitPredicate {
            trait_ref: ty::TraitRef::new(tcx, of(LangItem::Fn), [ty, gets]),
            polarity: ty::PredicatePolarity::Positive,
        })
    });
    let gives = signature.map_bound(|signature| {
        let gets = Ty::new_tup(tcx, signature.inputs());
        ty::ClauseKind::Projection(ty::ProjectionPredicate {
            projection_term: ty::AliasTerm::new(tcx, of(LangItem::FnOnceOutput), [ty, gets]),
            term: signature.output().into(),
        })
    });
    Ok(vec![ty::Upcast::upcast(call, tcx), ty::Upcast::upcast(gives, tcx)])
}

pub fn is_iterator<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let of = tcx.get_diagnostic_item(sym::Iterator);
    of.is_some_and(|of| generic::implements(tcx, generic::without_bounds(tcx), of, ty))
}

/// What an iterator is that a crate has a type for, but no path to it: an `Iterator<Item = T>`.
fn bounds_of_iterator<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, ty: Ty<'tcx>) -> Vec<ty::Clause<'tcx>> {
    let of = tcx.get_diagnostic_item(sym::Iterator).expect("it is one");
    let gives = tcx.associated_items(of).in_definition_order().find(|of| of.is_type()).expect("its `Item`");
    let is_one = ty::ClauseKind::Trait(ty::TraitPredicate {
        trait_ref: ty::TraitRef::new(tcx, of, [ty]),
        polarity: ty::PredicatePolarity::Positive,
    });
    let gives = ty::ClauseKind::Projection(ty::ProjectionPredicate {
        projection_term: ty::AliasTerm::new(tcx, gives.def_id, [ty]),
        term: generic::normalized(tcx, item, Ty::new_projection(tcx, gives.def_id, [ty])).into(),
    });
    [is_one, gives].map(|says| ty::Upcast::upcast(ty::Binder::dummy(says), tcx)).into()
}

/// The bound with the types that it stands for, comparable to others.
pub fn plain<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, bound: ty::Clause<'tcx>) -> ty::Clause<'tcx> {
    let kind = tcx.anonymize_bound_vars(generic::normalized(tcx, item, bound).kind());
    ty::Upcast::upcast(kind, tcx)
}
