//! Closures that Rust gives. A `pub type` gives a `Box<dyn Fn(A) -> R>` a name, and with that it is an object like any
//! other, with one method: `call`. What a function returns as `impl Fn(A) -> R` goes into such a box, if one fits. The same
//! holds for any other `impl Trait`, such as an `impl Iterator<Item = T>`.

use super::closures::Bounds;
use super::{Collector, Function, NAMELESS, Refusal};
use crate::borrows;
use crate::erased;
use crate::generic;
use crate::kinds::outcome;
use crate::marks::{ExposedType, Methods};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, FnSig, Region, Ty, TyCtxt, TypingEnv};
use rustc_span::sym;

/// The macro of the wrappers that calls a closure.
const CALL: &str = "called!";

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
    /// The trait object that a box or a counted pointer holds.
    fn held(&self, ty: Ty<'tcx>) -> Option<&'tcx ty::List<ty::PolyExistentialPredicate<'tcx>>> {
        let ty::Adt(adt, args) = *ty.kind() else { return None };
        let is_pointer = adt.is_box()
            || [sym::Arc, sym::Rc].iter().any(|name| self.tcx.is_diagnostic_item(*name, adt.did()));
        match *args.types().next().filter(|_| is_pointer)?.kind() {
            ty::Dynamic(bounds, _) => Some(bounds),
            _ => None,
        }
    }

    /// How the type is called, if it is a closure.
    fn call_kind(&self, ty: Ty<'tcx>) -> Option<ClosureKind> {
        self.tcx.fn_trait_kind_from_def_id(self.held(ty)?.principal_def_id()?)
    }

    /// The methods of `t`, if it is a closure.
    pub fn methods_of_closure(&mut self, t: &ExposedType) -> Option<Vec<Function>> {
        let kind = self.call_kind(t.ty(self.tcx))?;
        if let Methods::Listed(names) = &t.methods {
            let Some(other) = names.iter().find(|name| name.as_str() != "call") else {
                return Some(if names.is_empty() { Vec::new() } else { self.call_of(t, kind) });
            };
            self.error(other.span, t.name.as_str(), "is a closure, whose only method is `call`");
            return Some(Vec::new());
        }
        Some(self.call_of(t, kind))
    }

    fn call_of(&mut self, t: &ExposedType, kind: ClosureKind) -> Vec<Function> {
        self.scope = t.elements.clone();
        match self.call_method(t, kind) {
            Ok(function) => vec![function],
            Err(why) => {
                let message = format!("cannot be exposed: {}", erased::readable(why, &self.scope));
                self.error(t.span, &format!("{}::call", t.name), &message);
                Vec::new()
            }
        }
    }

    fn call_method(&mut self, t: &ExposedType, kind: ClosureKind) -> Result<Function, String> {
        let tcx = self.tcx;
        let alias = t.alias.expect("only a `pub type` can name one");
        let of_trait =
            self.held(t.ty(tcx)).and_then(|held| held.principal_def_id()).expect("a closure has one");
        // Whose parameters all lifetimes are, as for the methods of other types.
        let item = tcx.associated_items(of_trait).in_definition_order().find(|m| m.is_fn());
        let item = item.expect("the function that calls it").def_id;
        let lifetime =
            |of: DefId| Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(of)).into();
        let args = erased::arguments(tcx, alias, |_| erased::WORDS, |p| lifetime(p.def_id));
        let ty = tcx.type_of(alias).instantiate(tcx, args);
        let held = self.held(ty).expect("it was one with other lifetimes");
        let gets = held.principal().expect("the same").map_bound(|p| p.args.type_at(0));
        let gives = held.projection_bounds().next().map(|b| b.map_bound(|b| b.term.as_type()).transpose());
        let gives = gives.flatten().ok_or("it does not say what it gives")?;
        let free = |ty| generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, ty));
        let (gets, gives) = (free(gets), free(gives));
        let ty::Tuple(gets) = *gets.kind() else { return Err("its arguments are no list of types".into()) };

        // No lifetime of the arguments has this number.
        let of_call = Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(u32::MAX));
        let own = match kind {
            ClosureKind::Fn => Ty::new_imm_ref(tcx, of_call, ty),
            ClosureKind::FnMut => Ty::new_mut_ref(tcx, of_call, ty),
            ClosureKind::FnOnce => ty,
        };
        let refused = |name: &str, Refusal { ty, why }: Refusal<'tcx>| {
            format!("`{name}` has the type `{ty}`, which {why}")
        };
        let mut parameters = vec![("self".to_string(), self.parameter(own).map_err(|e| refused("self", e))?)];
        for (i, ty) in gets.iter().enumerate() {
            let name = format!("arg{i}");
            if self.closure(&Default::default(), item, ty).is_some() {
                return Err(format!(
                    "`{name}` is a closure itself, and Blood can give one to a function only"
                ));
            }
            let shape = self.parameter(ty).map_err(|e| refused(&name, e))?;
            parameters.push((name, shape));
        }
        let signature: FnSig<'tcx> = tcx.mk_fn_sig(
            [own].into_iter().chain(gets.iter()),
            gives,
            false,
            rustc_hir::Safety::Safe,
            rustc_abi::ExternAbi::Rust,
        );
        let (ok, error) = outcome::take::split(self, gives);
        let result = self.result(ok).map_err(|Refusal { ty, why }| format!("the result `{ty}` {why}"))?;
        let error = error.map(|e| self.error_type(item, e)).transpose()?;
        let known = borrows::Known::in_body(tcx, item, args, signature, gives);
        let borrows = borrows::sources(&known, signature, ok, &result, &parameters, &|ty| self.alias(ty))?;
        let object = self.objects[&self.erased(t.ty(tcx))].clone();
        let symbol = self.symbol(&format!("{}__call", t.name), format!("{}::call", t.name), t.span)?;
        if let Some(super::Shape::Message { name, .. }) = &error {
            self.messages.entry(name.clone()).or_insert((None, format!("{}::call", t.name)));
        }
        Ok(Function {
            owner: Some(t.name.to_string()),
            name: "call".into(),
            path: CALL.into(),
            symbol,
            lent_symbol: None,
            generics: Vec::new(),
            parameters,
            result,
            error,
            borrows,
            elements: object.elements,
            awaited: None,
            around: Default::default(),
            through: "",
            arrays: Vec::new(),
            is_turned: false,
        })
    }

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
                    let path = super::object_path(&self.paths[&alias], count, &[]);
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
