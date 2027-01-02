//! Type parameters that stand for any type of Blood's own. What a function may do with such a value has to be known
//! without the type, and `serde` is that: a parameter with `Serialize`, `Deserialize` or `DeserializeOwned` becomes the
//! type `Blood` of `bridge/`, which holds any value together with the description of its type.

use crate::erased;
use crate::kinds::apart;
use crate::kinds::closure::bounds::{Bounds, is_one};
use crate::reasons;
use crate::subset::{Collector, Refusal, Shape};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{
    self, Clause, ClauseKind, GenericArgsRef, GenericParamDefKind, Mutability, ParamEnv, TraitRef, Ty, TyCtxt, TypingEnv, Upcast,
};
use rustc_span::{DUMMY_SP, Symbol, sym};
use std::path::PathBuf;

/// One type parameter of a function.
#[derive(Clone)]
pub struct Value {
    pub name: String,
    /// Where it stands among all parameters of the function.
    index: u32,
    /// What Rust does with it: `Serialize`, and `Deserialize`.
    pub write: bool,
    pub read: bool,
    /// The function may keep the value for longer than the call.
    kept: bool,
    /// `false` for an `impl Serialize`, which no caller can name.
    pub is_named: bool,
}

impl Value {
    /// Whether it needs a copy of what Blood lends for the call.
    pub fn is_owned(&self) -> bool {
        self.kept || self.read
    }
}

/// Why no result is a `&` of one, or of what has one in it.
pub const LENT: &str = "is a borrow of a copy: return the value without the `&`";

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether the type parameters that the function itself has are values that cross as words and a text, if no mark picks
    /// types for them. That is the faster way for all that serde does with one. A function that wants more of a value, has it
    /// inside of something, or keeps it in a generic type, gets the value itself: see [`crate::erased`].
    pub fn asks_serde(&self, item: DefId) -> bool {
        let tcx = self.tcx;
        let own = self.own_types(item);
        let is_own = |ty: Ty<'tcx>| own.iter().any(|index| ty.is_param(*index));
        let mut without = own.clone();
        // More than serde, and all of it is something that such a value can do.
        let (mut has_more, mut is_possible) = (false, true);
        for bound in tcx.predicates_of(item).instantiate_identity(tcx).predicates {
            match bound.kind().skip_binder() {
                ClauseKind::Trait(of) if is_own(of.self_ty()) => {
                    if erased::is_of_serde(tcx, of.def_id()) {
                        without.retain(|index| !of.self_ty().is_param(*index));
                    } else if self.is_of_all_data(of.def_id()) {
                        continue;
                    } else if erased::known(tcx, of.def_id()).is_some() {
                        has_more = true;
                    } else {
                        is_possible = false;
                    }
                }
                // It may be asked for its type, which only a value itself has: see `kinds/apart`.
                ClauseKind::TypeOutlives(of) if is_own(of.0) && of.1.is_static() && apart::count(tcx).is_some() => has_more = true,
                _ => {}
            }
        }
        if without.len() == own.len() {
            return false;
        }
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate_identity());
        let output = self.future_output(item, signature.output()).unwrap_or(signature.output());
        let is_own_in = |ty: Ty<'tcx>| holds(ty, &is_own);
        let stands_alone = !self.is_for_a_closure(item, &is_own_in) && signature.inputs().iter().all(|ty| self.is_given_alone(*ty, &is_own))
            && self.is_result_alone(output, &is_own);
        !(is_possible && (has_more || !stands_alone || !without.is_empty()))
    }

    /// Whether a closure that the function takes gets such a value, or gives one: it is for the closure to say how it crosses.
    fn is_for_a_closure(&self, item: DefId, is_in: &dyn Fn(Ty<'tcx>) -> bool) -> bool {
        let bounds = self.tcx.predicates_of(item).instantiate_identity(self.tcx).predicates;
        bounds.iter().any(|bound| {
            let (of, mut parts) = match bound.kind().skip_binder() {
                ClauseKind::Trait(of) => (of.self_ty(), of.trait_ref.args[1..].to_vec()),
                ClauseKind::Projection(of) => (of.projection_term.self_ty(), vec![of.term.into_arg()]),
                _ => return false,
            };
            matches!(of.kind(), ty::Param(p) if is_one(self.tcx, item, p.index))
                && parts.drain(..).any(|part| part.as_type().is_some_and(is_in))
        }) || self.tcx.fn_sig(item).instantiate_identity().skip_binder().inputs().iter().any(|ty| {
            let parts = ty.walk().filter_map(|part| part.as_type());
            let mut closures = parts.filter_map(|ty| match ty.kind() {
                ty::Dynamic(bounds, _) => Some(*bounds),
                _ => None,
            });
            closures.any(|bounds| bounds.iter().any(|bound| match bound.skip_binder() {
                ty::ExistentialPredicate::Trait(of) => of.args.types().any(is_in),
                ty::ExistentialPredicate::Projection(of) => of.term.as_type().is_some_and(is_in),
                ty::ExistentialPredicate::AutoTrait(_) => false,
            }))
        })
    }

    /// The numbers of the type parameters that the function itself has and that stand for no closure.
    fn own_types(&self, item: DefId) -> Vec<u32> {
        let own = self.tcx.generics_of(item).own_params.iter();
        let own = own.filter(|p| !matches!(p.kind, GenericParamDefKind::Lifetime)).map(|p| p.index);
        own.filter(|index| !is_one(self.tcx, item, *index)).collect()
    }

    /// Whether `args` leaves the values of [`Self::asks_serde`] what they are. A mark can have picked types for them.
    pub fn has_serde_values(&self, item: DefId, args: GenericArgsRef<'tcx>) -> bool {
        let is_itself = |index: &u32| args[*index as usize].as_type().is_some_and(|ty| ty.is_param(*index));
        self.own_types(item).iter().any(is_itself) && self.asks_serde(item)
    }

    /// Whether the values in an argument are in places for one that crosses as words: alone or in a list, by value or as a `&`.
    fn is_given_alone(&self, ty: Ty<'tcx>, is_own: &dyn Fn(Ty<'tcx>) -> bool) -> bool {
        let by_value = match *ty.kind() {
            ty::Ref(_, to, Mutability::Not) => to,
            _ => ty,
        };
        match *by_value.kind() {
            ty::Slice(of) if is_own(of) => true,
            _ => self.is_alone(by_value, is_own),
        }
    }

    fn is_result_alone(&self, ty: Ty<'tcx>, is_own: &dyn Fn(Ty<'tcx>) -> bool) -> bool {
        match *ty.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => self.is_result_alone(args.type_at(0), is_own),
            ty::Adt(adt, args) if self.is_result(adt) => {
                self.is_result_alone(args.type_at(0), is_own) && !holds(args.type_at(1), is_own)
            }
            ty::Tuple(parts) => parts.iter().all(|part| self.is_result_alone(part, is_own)),
            // It has all type parameters, whatever it is.
            ty::Alias(..) => true,
            _ => self.is_alone(ty, is_own),
        }
    }

    /// Whether the type is a value or a `Vec` of them, or has none in it.
    fn is_alone(&self, ty: Ty<'tcx>, is_own: &dyn Fn(Ty<'tcx>) -> bool) -> bool {
        let list = match ty.kind() {
            ty::Adt(adt, args) if self.is_vec(*adt) => is_own(args.type_at(0)),
            _ => false,
        };
        is_own(ty) || list || !holds(ty, is_own)
    }

    /// Whether any value that is only data has the trait.
    fn is_of_all_data(&self, trait_: DefId) -> bool {
        let tcx = self.tcx;
        let name = tcx.item_name(trait_);
        let is_plain = matches!(
            name.as_str(),
            "Clone" | "Send" | "Sync" | "Unpin" | "Debug" | "UnwindSafe" | "RefUnwindSafe"
        );
        is_plain && tcx.crate_name(trait_.krate).as_str() == "core"
            || [LangItem::Sized, LangItem::MetaSized, LangItem::PointeeSized]
                .iter()
                .any(|sized| tcx.is_lang_item(trait_, *sized))
    }

    /// The type parameters of the function that stand for no closure, or why Blood cannot fill one.
    pub fn values(&mut self, item: DefId, closures: &Bounds<'tcx>) -> Result<Vec<Value>, String> {
        let tcx = self.tcx;
        let generics = tcx.generics_of(item);
        let mut values = Vec::new();
        // Those of an `impl` are lifetimes, or a `pub type` says what they are.
        for parameter in &generics.own_params {
            match parameter.kind {
                GenericParamDefKind::Lifetime => {}
                GenericParamDefKind::Type { .. } if closures.has(parameter.index) => {}
                GenericParamDefKind::Type { synthetic, .. } => values.push(Value {
                    name: parameter.name.to_string(),
                    index: parameter.index,
                    write: false,
                    read: false,
                    kept: false,
                    is_named: !synthetic,
                }),
                GenericParamDefKind::Const { .. } => return Err(reasons::a_constant().into()),
            }
        }
        let mut missing = None;
        for bound in tcx.predicates_of(item).instantiate_identity(tcx).predicates {
            match bound.kind().skip_binder() {
                ClauseKind::Trait(of) => {
                    let Some(value) = values.iter_mut().find(|v| of.self_ty().is_param(v.index)) else {
                        continue;
                    };
                    let name = tcx.item_name(of.def_id());
                    let krate = of.def_id().krate;
                    let is_serde = erased::is_of_serde(tcx, of.def_id());
                    match name.as_str() {
                        "Serialize" if is_serde => value.write = true,
                        "Deserialize" | "DeserializeOwned" if is_serde => value.read = true,
                        _ if self.is_of_all_data(of.def_id()) => {}
                        _ => missing = missing.or(Some((value.index, name))),
                    }
                    if is_serde && self.serde.is_none() {
                        let source = tcx.used_crate_source(krate);
                        self.serde = source.rlib.clone().or_else(|| source.rmeta.clone());
                    }
                }
                ClauseKind::TypeOutlives(bound) => {
                    let value = values.iter_mut().find(|v| bound.0.is_param(v.index));
                    if let Some(value) = value {
                        value.kept = true;
                    }
                }
                _ => {}
            }
        }
        if let Some(Value { name, .. }) = values.iter().find(|v| !v.write && !v.read) {
            return Err(reasons::only_one_with_serde(name));
        }
        if let Some((index, bound)) = missing {
            let name = &values.iter().find(|v| v.index == index).expect("it is from there").name;
            return Err(reasons::more_than_serde(name, bound));
        }
        if values.len() > MOST {
            return Err(format!("it has more than {MOST} type parameters"));
        }
        Ok(values)
    }

    /// The place among the values of the function that is being described, if the type is one.
    pub fn value(&self, ty: Ty<'tcx>) -> Option<usize> {
        self.values.iter().position(|v| ty.is_param(v.index))
    }

    /// A value, or a list of values that crosses as one: Blood's own list, which has `std.Serde` if its elements do.
    pub fn value_shape(&self, ty: Ty<'tcx>) -> Option<Shape> {
        match ty.kind() {
            ty::Adt(adt, args) if self.is_vec(*adt) => self.value_list(args.type_at(0)),
            _ => {
                let of = self.value(ty)?;
                Some(Shape::Value { of, owned: self.values[of].is_owned(), list: false })
            }
        }
    }

    /// A list with such elements, if they are values.
    pub fn value_list(&self, element: Ty<'tcx>) -> Option<Shape> {
        let of = self.value(element)?;
        Some(Shape::Value { of, owned: self.values[of].is_owned(), list: true })
    }

    /// Says what to do about a value in a place where none can be.
    pub fn about_value(&self, refusal: Refusal<'tcx>) -> Refusal<'tcx> {
        let ty = refusal.ty.peel_refs();
        let held = match self.value_shape(ty) {
            // The place is right, and something else is wrong.
            Some(_) => None,
            None => ty.walk().filter_map(|part| part.as_type()).find(|part| self.value(*part).is_some()),
        };
        let is_list = matches!(ty.kind(), ty::Slice(of) if self.value(*of).is_some());
        match held {
            Some(value) if !is_list => {
                Refusal { why: reasons::holds_a_value(value).into(), ..refusal }
            }
            _ => refusal,
        }
    }

    /// Whether the bound is about a value. A `Deserialize<'a>` lets the value borrow, but this one never does.
    pub fn is_of_value(&self, bound: Clause<'tcx>) -> bool {
        let ty = match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => of.self_ty(),
            ClauseKind::TypeOutlives(of) => of.0,
            _ => return false,
        };
        self.value(ty).is_some()
    }
}

/// Whether there is such a type in `ty`.
fn holds<'tcx>(ty: Ty<'tcx>, is_one: &dyn Fn(Ty<'tcx>) -> bool) -> bool {
    ty.walk().filter_map(|part| part.as_type()).any(is_one)
}

/// The size of `EXPECTED` in `bridge/description.rs`.
const MOST: usize = 8;

/// Where the crate is whose traits the bounds are. The wrappers use it by that, so the crate itself does not have to
/// depend on it.
pub type Serde = Option<PathBuf>;

/// `env`, where a value can go to another thread and be used from several. The function may not ask for that, but the
/// type that it gets is so, whatever Blood's type is: words and a text.
pub fn known_to_be_send<'tcx>(tcx: TyCtxt<'tcx>, env: TypingEnv<'tcx>, values: &[Value]) -> TypingEnv<'tcx> {
    let send = tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library");
    let sync = tcx.require_lang_item(LangItem::Sync, DUMMY_SP);
    let promised = values.iter().flat_map(|value| {
        let ty = Ty::new_param(tcx, value.index, Symbol::intern(&value.name));
        [send, sync].map(|of| TraitRef::new(tcx, of, [ty]).upcast(tcx))
    });
    let bounds = env.param_env.caller_bounds().iter().chain(promised);
    TypingEnv { param_env: ParamEnv::new(tcx.mk_clauses_from_iter(bounds)), ..env }
}
