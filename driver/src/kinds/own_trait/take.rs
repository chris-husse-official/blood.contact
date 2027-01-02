//! Which traits Blood can have, and what their functions take and give.

use super::{FIRST, OwnFunction, OwnTrait, need};
use crate::erased;
use crate::kinds::closure::Closure;
use crate::kinds::closure::lent::Lends;
use crate::marks::is_marked;
use crate::subset::{Collector, Shape};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_hir::{Safety, UseKind};
use rustc_middle::ty::{FnSig, GenericArgs, GenericParamDefKind, TraitRef, Ty, TyCtxt};
use rustc_span::{Span, Symbol};
use std::sync::Mutex;

const INSIDE: &str = "takes or gives an object with values of the type inside: pass the values themselves, a list or an `Option` of them";

/// A trait with the mark, one of this crate or the `pub use` of another's.
pub struct Marked {
    pub item: DefId,
    /// Its name in Blood.
    pub name: String,
    /// Whether it has a function without a value of the type, which the trait does not have by itself.
    asks_without_value: bool,
    /// Its parameters of which a function gives a value and takes none: the number of each.
    gives: Vec<usize>,
    span: Span,
}

/// The traits with the mark. Every question about what a value of Blood has goes by them.
pub fn all(tcx: TyCtxt<'_>) -> &'static [Marked] {
    let known = *ALL.lock().expect("nothing panics with it");
    known.unwrap_or_else(|| find(tcx))
}

/// Those of the run that `tcx` is of.
static ALL: Mutex<Option<&'static [Marked]>> = Mutex::new(None);

/// Looks for them anew. The driver describes a crate more than once, each time with more in it (see [`crate::given`]), and
/// the number of an item holds for one run.
pub fn find(tcx: TyCtxt<'_>) -> &'static [Marked] {
    let all: Vec<_> = tcx.hir_crate_items(()).definitions().filter_map(|item| marked(tcx, item)).collect();
    let all: &'static [Marked] = all.leak();
    *ALL.lock().expect("nothing panics with it") = Some(all);
    all
}

fn marked(tcx: TyCtxt<'_>, local: LocalDefId) -> Option<Marked> {
    let of = local.to_def_id();
    let (item, name) = match tcx.def_kind(of) {
        DefKind::Trait if is_marked(tcx, of, "visible") => (of, tcx.item_name(of)),
        DefKind::Use if is_marked(tcx, of, "expose") => re_exported(tcx, local)?,
        _ => return None,
    };
    let functions = tcx.associated_items(item).in_definition_order().filter(|f| f.is_fn() && !f.defaultness(tcx).has_value());
    let signatures: Vec<_> = functions.map(|f| tcx.fn_sig(f.def_id).instantiate_identity().skip_binder()).collect();
    let takes = |of: &FnSig<'_>, p: u32| of.inputs().iter().any(|ty| ty.peel_refs().is_param(p));
    let gives = |of: &FnSig<'_>, p: u32| of.output().walk().filter_map(|part| part.as_type()).any(|ty| ty.is_param(p));
    let asks_without_value = signatures.iter().any(|of| !takes(of, 0));
    let others = tcx.generics_of(item).own_params.iter().skip(1).map(|p| p.index);
    let gives = others.filter(|p| signatures.iter().any(|of| gives(of, *p) && !takes(of, *p))).map(|p| p as usize).collect();
    Some(Marked { item, name: name.to_string(), asks_without_value, gives, span: tcx.def_span(of) })
}

/// Those of `others`, the parameters that the bound has for the trait `of`, of which Rust gets values that nothing comes with.
pub fn given<'a>(tcx: TyCtxt<'_>, of: DefId, others: &'a [usize]) -> impl Iterator<Item = usize> + 'a {
    let gives = all(tcx).iter().find(|own| own.item == of).map_or(&[][..], |own| &own.gives);
    gives.iter().filter_map(|p| others.get(p - 1).copied())
}

/// Whether the need is a trait with a function that no value comes to: then the call has to say which type it is for.
pub fn asks_without_value(need: &str) -> bool {
    let Some((name, _)) = need::parts(need) else { return false };
    let known = *ALL.lock().expect("nothing panics with it");
    known.into_iter().flatten().any(|of| of.asks_without_value && of.name == name)
}

/// The trait of another crate that a `pub use` brings, and the name that it gives it.
pub fn re_exported(tcx: TyCtxt<'_>, local: LocalDefId) -> Option<(DefId, Symbol)> {
    let (path, UseKind::Single(name)) = tcx.hir_expect_item(local).expect_use() else { return None };
    match path.res.type_ns {
        Some(Res::Def(DefKind::Trait, item)) if !item.is_local() => Some((item, name.name)),
        _ => None,
    }
}

/// The name of the trait in Blood, if it is one of these.
pub fn name(tcx: TyCtxt<'_>, trait_: DefId) -> Option<&'static str> {
    all(tcx).iter().find(|of| of.item == trait_).map(|of| of.name.as_str())
}

/// What a value needs for the bound, if it is one with such a trait, and the numbers of the trait's parameters.
pub fn need<'tcx>(tcx: TyCtxt<'tcx>, of: TraitRef<'tcx>) -> Option<Result<(&'static str, Vec<usize>), String>> {
    let name = name(tcx, of.def_id)?;
    let others = of.args.types().skip(1).map(|ty| erased::parameter(tcx, ty)).collect::<Option<Vec<_>>>();
    Some(others.map(|others| (need::need(name, &others), others)).ok_or_else(|| format!("it needs `{of}`, and {FIXED}")))
}

/// Why a bound with other arguments than type parameters is none for a value of Blood.
pub const FIXED: &str = "Blood knows the trait with other type parameters alone: write a trait without any for one type";

/// The bounds that hold for the values of Blood, for the first parameters that a function has. `size` says how many words those of
/// each have.
pub fn assumed<'tcx>(tcx: TyCtxt<'tcx>, size: impl Fn(usize) -> usize + Copy) -> impl Iterator<Item = TraitRef<'tcx>> {
    all(tcx).iter().flat_map(move |of| {
        let parameters: Vec<_> = tcx.generics_of(of.item).own_params.iter().collect();
        let most = if parameters.len() == 1 { MOST } else { MOST_WITH_OTHERS };
        let stands = parameters.iter().map(|p| {
            let ways = if erased::is_copy(tcx, of.item, p.index) { &[true][..] } else { &[false, true] };
            (0..most).flat_map(|n| ways.iter().map(move |is_copy| n * 2 + *is_copy as usize)).collect()
        });
        let stands: Vec<Vec<usize>> = if can_have_arguments(tcx, of.item) { stands.collect() } else { vec![Vec::new()] };
        erased::choices(&stands).into_iter().map(move |one| {
            let types = one.into_iter().map(|n| erased::stand_in(tcx, size(n / 2), n / 2, n % 2 == 1));
            TraitRef::new(tcx, of.item, types)
        })
    })
}

/// Of so many type parameters each may ask for a trait that Blood implements, and of so many for one that has some itself.
const MOST: usize = 8;
const MOST_WITH_OTHERS: usize = 4;

/// Whether all that the trait takes are types, and not too many.
pub fn can_have_arguments(tcx: TyCtxt<'_>, of: DefId) -> bool {
    let all = &tcx.generics_of(of).own_params;
    all.len() <= 1 + MOST_OF && all.iter().all(|p| matches!(p.kind, GenericParamDefKind::Type { .. }))
}

/// How many type parameters a trait can have.
const MOST_OF: usize = 2;

impl<'tcx> Collector<'_, 'tcx> {
    /// Describes each trait, or reports why Blood cannot have it.
    pub fn own_traits(&mut self) -> Vec<OwnTrait> {
        let (tcx, mut number) = (self.tcx, FIRST);
        let mut found = Vec::new();
        for of in all(tcx) {
            match self.own_trait(of, &mut number) {
                Ok(own) => found.push(own),
                Err(why) => {
                    tcx.dcx().span_err(of.span, format!("`{}` cannot be a trait in Blood: {why}", of.name));
                }
            }
        }
        found
    }

    fn own_trait(&mut self, marked: &Marked, number: &mut usize) -> Result<OwnTrait, String> {
        let (tcx, of) = (self.tcx, marked.item);
        let path = self.paths.get(&of).ok_or("the wrappers cannot name it: make each module on the way to it `pub(crate)`")?;
        let path = path.clone();
        if !can_have_arguments(tcx, of) {
            return Err(format!("it has a parameter that is no type, or more than {MOST_OF}"));
        }
        if tcx.trait_def(of).safety == Safety::Unsafe {
            return Err("it is `unsafe`, and nothing in Blood promises what it asks for".into());
        }
        let parameters = &tcx.generics_of(of).own_params;
        let is_copy: Vec<bool> = parameters.iter().map(|p| erased::is_copy(tcx, of, p.index)).collect();
        let values: Vec<_> = is_copy.iter().enumerate().map(|(p, is)| erased::stand_in(tcx, erased::WORDS, p, *is)).collect();
        // The value itself is a `T` in the view.
        self.scope = vec![Symbol::intern("T")];
        for p in &parameters[1..] {
            let others = (2..).map(|n| Symbol::intern(&format!("{}{n}", p.name)));
            let is_free = |name: &Symbol| !self.scope.contains(name) && parameters[1..].iter().all(|other| other.index == p.index || other.name != *name);
            let name = [p.name].into_iter().chain(others).find(is_free).expect("there is always one more");
            self.scope.push(name);
        }
        let mut functions = Vec::new();
        for item in tcx.associated_items(of).in_definition_order() {
            // Blood has no say in what the trait does by itself.
            if item.defaultness(tcx).has_value() {
                continue;
            }
            let name = item.opt_name().map(|name| name.to_string()).unwrap_or_default();
            if !item.is_fn() {
                return Err(format!("`{name}` is a type or a constant, and not a function"));
            }
            let function = self.own_function(item.def_id, &values, *number);
            functions.push(function.map_err(|why| format!("`{name}` {why}"))?);
            *number += 1;
        }
        let of = self.scope.iter().map(Symbol::to_string).zip(is_copy.iter().copied()).skip(1).collect();
        Ok(OwnTrait { name: marked.name.clone(), path, is_copy: is_copy[0], of, functions })
    }

    fn own_function(&self, item: DefId, values: &[Ty<'tcx>], number: usize) -> Result<OwnFunction, String> {
        let tcx = self.tcx;
        if !tcx.generics_of(item).own_params.is_empty() {
            return Err("has parameters for types or lifetimes of its own".into());
        }
        let args = GenericArgs::for_item(tcx, item, |p, _| values[p.index as usize].into());
        let signature = tcx.fn_sig(item).instantiate(tcx, args);
        if signature.safety() == Safety::Unsafe || tcx.asyncness(item).is_async() {
            return Err("is `unsafe` or `async`".into());
        }
        let gives = erased::new_in(tcx, signature.skip_binder().output(), 1);
        let inputs = signature.skip_binder().inputs();
        let knows = |p: usize| inputs.iter().position(|ty| erased::parameter(tcx, ty.peel_refs()) == Some(p));
        let others = gives.into_iter().map(|p| (p, knows(p))).collect();
        let knows = knows(0);
        let (mut calls, types, lenders) = self.called_by_trait(item, signature).map_err(|why| format!("takes or gives `{}`, which {}", why.ty, why.why))?;
        if gives_text(&calls) {
            calls.result.put = None;
        }
        match calls.result.lends {
            Some(Lends::Arguments) => check_lenders(tcx.associated_item(item).is_method(), &lenders, inputs, &calls)?,
            Some(Lends::Static) => return Err("gives a borrow that lives for ever, which no function of a trait in Blood can promise".into()),
            None => {}
        }
        if has_values_inside(&calls) {
            return Err(INSIDE.into());
        }
        let names = tcx.fn_arg_idents(item).iter().enumerate();
        let parameters = names.map(|(i, name)| match name {
            Some(name) => name.to_string(),
            None => format!("arg{i}"),
        });
        Ok(OwnFunction { name: tcx.item_name(item).to_string(), number, parameters: parameters.collect(), types, knows, others, calls, lenders })
    }
}

/// Whether the answer, a borrow, can be a part of each of `lenders`, and whether the `impl` in the wrappers, which has no names for
/// lifetimes, says the same as the trait.
fn check_lenders(is_method: bool, lenders: &[usize], inputs: &[Ty<'_>], calls: &Closure) -> Result<(), String> {
    let is_in_place = |i: &usize| {
        let shape = &calls.parameters[*i].shape;
        matches!(shape.optional().unwrap_or(shape), Shape::Str | Shape::Slice { mutable: false, .. } | Shape::Ref { mutable: false, .. })
    };
    if !lenders.iter().all(is_in_place) {
        return Err("gives a borrow of something that Blood has only a copy of".into());
    }
    let can_lend = inputs.iter().filter(|ty| ty.walk().any(|part| part.as_region().is_some())).count();
    let is_of_self = is_method && lenders.contains(&0);
    if can_lend > 1 && !is_of_self { Err("gives a borrow of something else than `self`".into()) } else { Ok(()) }
}

/// Whether the function gives a text, which is the one thing that has a way of its own.
pub fn gives_text(calls: &Closure) -> bool {
    calls.error.is_none() && matches!(calls.result.shape, Shape::String)
}

/// Whether an object with values of the type inside crosses, or data that serde would write with such a value in it.
fn has_values_inside(calls: &Closure) -> bool {
    let given = calls.parameters.iter().map(|given| &given.shape);
    given.chain(calls.answers().map(|answer| &answer.shape)).any(|shape| {
        matches!(shape, Shape::Value { .. }) || !shape.generic_types().is_empty()
    })
}
