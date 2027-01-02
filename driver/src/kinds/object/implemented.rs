//! A trait of Rust's for a value of Blood, as `Box<dyn Plugin>`: what a closure is for one function, for all that a trait has.
//!
//! The driver writes a struct into the crate that holds the value and a function for each method, and implements the trait with
//! these. What makes one is the function `new` of the box: `Rust.BoxPlugin.new(move state, { state => .. })` has a parameter for
//! each method that the trait does not do itself, in the order of the trait, those of the traits above it first. Each gets the
//! value as its first argument. What the trait does itself stays as it is.
//!
//! - Such a function captures nothing, so all that it needs is in the value. Of a trait with one method it is a closure that Rust
//!   keeps, which has the value as its state: see [`crate::kinds::closure_kept`]. For several, which share the value, each is a
//!   function pointer: see [`crate::kinds::closure_kept::pointed`].
//! - A text that a method lends of `self` alone is a text of its own in Blood, which the struct keeps from the first call on.
//! - An error that Blood cannot make is its text, if it can be made of one.

use crate::borrows;
use crate::generic;
use crate::given::Writer;
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, GenericArgs, Region, Ty, TyCtxt};
use rustc_span::{DUMMY_SP, Symbol, sym};
use std::fmt::Write;

/// What makes one in the source of the driver's module.
pub struct Implemented {
    /// The struct and its `impl`s.
    pub items: String,
    /// The function `new`.
    pub new: String,
}

/// A trait object that has a name.
pub struct Boxed<'a, 'tcx> {
    /// That of the struct.
    pub name: &'a str,
    pub of: Ty<'tcx>,
    /// What makes it of a value, up to that.
    pub new: &'static str,
    /// Its type parameters.
    pub scope: &'a [Symbol],
}

/// The parts while they are found.
#[derive(Default)]
struct Parts {
    /// Of the value.
    bounds: Vec<&'static str>,
    /// Those of the traits for which the value itself has to have the trait.
    passed_on: Vec<(&'static str, &'static str)>,
    /// Each trait with its types and the numbers of its methods.
    traits: Vec<(String, String, Vec<usize>)>,
    methods: Vec<Method>,
}

/// A method that Blood has to write.
struct Method {
    name: String,
    /// That of the field.
    field: String,
    is_mut: bool,
    /// How many lifetimes it has. The first is that of `self`.
    lifetimes: usize,
    names: Vec<String>,
    gets: Vec<String>,
    gives: String,
    /// What the function of Blood gives.
    answers: String,
    /// Whether the struct keeps the text that it gives.
    is_kept_text: bool,
    /// What makes the error of a text.
    from_text: Option<&'static str>,
}

impl Method {
    fn all_lifetimes(&self, from: usize) -> String {
        let all: Vec<_> = (from..self.lifetimes).map(|n| format!("'m{n}")).collect();
        if all.is_empty() { String::new() } else { format!("<{}>", all.join(", ")) }
    }

    /// Whether a closure can be there for it, which does not see `self`.
    fn can_be_closure(&self) -> bool {
        !self.gets.iter().chain([&self.answers]).any(|ty| ty.contains("'m0"))
    }

    /// The method in the `impl`, which calls `call` with its arguments in front of `names`.
    fn source(&self, called: &str, first: Option<&str>) -> String {
        let Method { name, field, is_mut, names, gets, gives, is_kept_text, from_text, .. } = self;
        let passed: Vec<_> = first.into_iter().chain(names.iter().map(String::as_str)).collect();
        let mut call = format!("({called})({})", passed.join(", "));
        if *is_kept_text {
            call = format!("self.{field}_text.get_or_init(|| {call})");
        }
        if let Some(from_text) = from_text {
            call = format!("{call}.map_err({from_text})");
        }
        let declared: String = names.iter().zip(gets).map(|(name, ty)| format!(", {name}: {ty}")).collect();
        format!("fn {name}{}(&'m0 {}self{declared}) -> {gives} {{ {call} }} ", self.all_lifetimes(0), if *is_mut { "mut " } else { "" })
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The trait object for a value of Blood. The error says why there can be none.
    pub fn implemented(&self, boxed: &Boxed<'_, 'tcx>) -> Result<Implemented, String> {
        let tcx = self.tcx;
        let ty::Dynamic(says, _) = *boxed.of.kind() else { unreachable!("a trait object") };
        let principal = says.principal().expect("it has a trait").with_self_ty(tcx, boxed.of);
        let mut parts = Parts::default();
        for auto in says.auto_traits() {
            self.auto(&mut parts, auto)?;
        }
        let mut traits: Vec<_> = rustc_type_ir::elaborate::supertraits(tcx, principal).collect();
        traits.reverse();
        for one in traits {
            let one = one.no_bound_vars().ok_or("a trait above it is for every lifetime")?;
            self.implement(&mut parts, boxed, one)?;
        }
        Ok(written(boxed, &parts))
    }

    fn auto(&self, parts: &mut Parts, auto: DefId) -> Result<(), String> {
        let tcx = self.tcx;
        let bound = match () {
            _ if tcx.is_diagnostic_item(sym::Send, auto) => "rt::marker::Send",
            _ if tcx.is_lang_item(auto, LangItem::Sync) => "rt::marker::Sync",
            _ if tcx.is_lang_item(auto, LangItem::Unpin) => "rt::marker::Unpin",
            _ => return Err(format!("no value of Blood is known to be `{}`", tcx.item_name(auto))),
        };
        if !parts.bounds.contains(&bound) {
            parts.bounds.push(bound);
        }
        Ok(())
    }

    fn implement(&self, parts: &mut Parts, boxed: &Boxed<'_, 'tcx>, one: ty::TraitRef<'tcx>) -> Result<(), String> {
        let (tcx, trait_) = (self.tcx, one.def_id);
        if [LangItem::Sized, LangItem::MetaSized, LangItem::PointeeSized].iter().any(|item| tcx.is_lang_item(trait_, *item)) {
            return Ok(());
        }
        if tcx.trait_is_auto(trait_) {
            return self.auto(parts, trait_);
        }
        for (of, path, text) in [(sym::Debug, "rt::fmt::Debug", "{:?}"), (sym::Display, "rt::fmt::Display", "{}")] {
            if tcx.is_diagnostic_item(of, trait_) {
                parts.bounds.push(path);
                parts.passed_on.push((path, text));
                return Ok(());
            }
        }
        let shown = tcx.item_name(trait_);
        if !tcx.trait_impls_of(trait_).blanket_impls().is_empty() {
            return Err(format!("every type with some other trait has `{shown}`"));
        }
        if tcx.trait_def(trait_).safety.is_unsafe() {
            return Err(format!("`{shown}` is unsafe to implement"));
        }
        let writer = || Writer::new(self, Vec::new(), boxed.scope);
        let path = writer().trait_(trait_, one.args).ok_or(format!("`{shown}` cannot be named from here"))?;
        let (mut types, mut methods) = (String::new(), Vec::new());
        for item in tcx.associated_items(trait_).in_definition_order() {
            if item.is_type() {
                let is = generic::normalized(tcx, trait_, Ty::new_projection(tcx, item.def_id, one.args));
                let is = writer().source(is).ok_or(format!("`{}` has no name", item.name()))?;
                let _ = write!(types, "type {} = {is}; ", item.name());
            } else if item.is_fn() && !item.defaultness(tcx).has_value() {
                let mut method = self.method_by_blood(boxed, item, one).map_err(|why| format!("its method `{}` {why}", item.name()))?;
                while method.field == "state" || parts.methods.iter().any(|known| known.field == method.field) {
                    method.field.push('_');
                }
                methods.push(parts.methods.len());
                parts.methods.push(method);
            }
        }
        parts.traits.push((path, types, methods));
        Ok(())
    }

    fn method_by_blood(&self, boxed: &Boxed<'_, 'tcx>, item: &ty::AssocItem, one: ty::TraitRef<'tcx>) -> Result<Method, String> {
        let tcx = self.tcx;
        if !tcx.generics_of(item.def_id).own_params.is_empty() {
            return Err("has parameters of its own".into());
        }
        let signature = tcx.fn_sig(item.def_id).instantiate(tcx, one.args);
        let signature = generic::normalized(tcx, item.def_id, tcx.liberate_late_bound_regions(item.def_id, signature));
        if signature.safety.is_unsafe() {
            return Err("is unsafe".into());
        }
        let first = signature.inputs().first().map(|first| *first.kind());
        let Some(ty::Ref(own, _, by)) = first.filter(|of| matches!(of, ty::Ref(_, to, _) if *to == boxed.of)) else {
            return Err("takes `self` in another way than as `&self` or `&mut self`".into());
        };
        let (is_mut, gets) = (by.is_mut(), &signature.inputs()[1..]);
        let output = signature.output();
        let mut lifetimes: Vec<Region<'tcx>> = vec![own];
        for lifetime in gets.iter().chain([&output]).flat_map(|ty| borrows::lifetimes(tcx, *ty)) {
            if !lifetime.is_static() && !lifetimes.contains(&lifetime) {
                lifetimes.push(lifetime);
            }
        }
        let write = |ty: Ty<'tcx>| {
            let source = Writer::new(self, lifetimes.clone(), boxed.scope).source(ty);
            // `'a` is for the type that is implemented.
            source.map(|source| source.replace("'a", "'m")).ok_or(format!("has the type `{ty}`, which cannot be named from here"))
        };
        let gets = gets.iter().map(|ty| write(*ty)).collect::<Result<Vec<_>, _>>()?;
        let gives = write(output)?;
        let (mut answers, mut from_text) = (gives.clone(), None);
        let is_lent_text = matches!(*output.kind(), ty::Ref(of, to, by) if to.is_str() && by.is_not() && of == own);
        let is_kept_text = is_lent_text && gets.is_empty() && !is_mut;
        if is_kept_text {
            answers = "rt::string::String".into();
        } else if let ty::Adt(adt, args) = *output.kind()
            && self.is_result(adt)
        {
            from_text = self.made_of_text(args.type_at(1));
            if from_text.is_some() {
                answers = format!("rt::result::Result<{}, rt::string::String>", write(args.type_at(0))?);
            }
        }
        let names = tcx.fn_arg_idents(item.def_id).iter().skip(1).enumerate();
        let names = names.map(|(i, name)| name.filter(|name| name.name.as_str() != "_").map_or(format!("arg{i}"), |name| name.to_string())).collect();
        let name = tcx.item_ident(item.def_id).to_string();
        Ok(Method { field: name.trim_start_matches("r#").into(), name, is_mut, lifetimes: lifetimes.len(), names, gets, gives, answers, is_kept_text, from_text })
    }

    /// What makes the error `ty` of a text, if Blood has no other way to make one.
    fn made_of_text(&self, ty: Ty<'tcx>) -> Option<&'static str> {
        let tcx = self.tcx;
        if self.exposed_as(ty).is_some() || self.plain(ty).is_some() {
            return None;
        }
        if is_io_error(tcx, ty) {
            return Some("rt::io::Error::other");
        }
        let from = tcx.get_diagnostic_item(sym::From)?;
        let string = tcx.type_of(tcx.require_lang_item(LangItem::String, DUMMY_SP)).instantiate_identity();
        let args = GenericArgs::for_item(tcx, from, |p, _| if p.index == 0 { ty.into() } else { string.into() });
        generic::holds(tcx, generic::without_bounds(tcx), ty::TraitRef::new_from_args(tcx, from, args)).then_some("rt::convert::Into::into")
    }
}

/// The source of both.
fn written(boxed: &Boxed<'_, '_>, parts: &Parts) -> Implemented {
    let Boxed { name, new, scope, .. } = boxed;
    let more: String = scope.iter().map(|p| format!(", {p}")).collect();
    let more_declared: String = scope.iter().map(|p| format!(", {p}: 'static")).collect();
    let bounds: String = parts.bounds.iter().map(|bound| format!("{bound} + ")).collect();
    let closure = match &parts.methods[..] {
        [one] if parts.passed_on.is_empty() && one.can_be_closure() => Some(one),
        _ => None,
    };
    let (mut fields, mut parameters, mut values) = (String::new(), String::new(), String::new());
    for method in &parts.methods {
        let Method { field, gets, answers, is_mut, .. } = method;
        if method.is_kept_text {
            let _ = write!(fields, ", {field}_text: rt::sync::OnceLock<rt::string::String>");
            let _ = write!(values, ", {field}_text: rt::sync::OnceLock::new()");
        }
        if closure.is_none() {
            let first = format!("&'m0 {}S", if *is_mut { "mut " } else { "" });
            let gets = [first].iter().chain(gets).cloned().collect::<Vec<_>>().join(", ");
            let pointer = format!("for{} fn({gets}) -> {answers}", method.all_lifetimes(0));
            let _ = write!(fields, ", {field}: {pointer}");
            let _ = write!(parameters, ", {field}: {pointer}");
            let _ = write!(values, ", {field}");
        }
    }
    // The value, or the closure that has it.
    let bound = closure.map_or(String::new(), |of| {
        let lifetimes = of.all_lifetimes(1);
        let every = if lifetimes.is_empty() { String::new() } else { format!("for{lifetimes} ") };
        format!("{every}rt::ops::{}({}) -> {} + ", if of.is_mut { "FnMut" } else { "Fn" }, of.gets.join(", "), of.answers)
    });
    let first = closure.map_or("state", |of| &of.field);
    let declared = format!("S: {bound}{bounds}'static");
    let mut items = format!("    pub struct {name}<S{more}> {{ state: S, of: rt::marker::PhantomData<fn() -> ({})>{fields} }}\n", scope.iter().map(|p| format!("{p},")).collect::<String>());
    for (path, text) in &parts.passed_on {
        let _ = writeln!(
            items,
            "    impl<{declared}{more_declared}> {path} for {name}<S{more}> {{ fn fmt(&self, to: &mut rt::fmt::Formatter<'_>) -> rt::fmt::Result {{ rt::write!(to, \"{text}\", self.state) }} }}"
        );
    }
    for (path, types, methods) in &parts.traits {
        let _ = write!(items, "    impl<{declared}{more_declared}> {path} for {name}<S{more}> {{ {types}");
        for method in methods.iter().map(|i| &parts.methods[*i]) {
            items += &match closure {
                Some(_) => method.source("self.state", None),
                None => method.source(&format!("self.{}", method.field), Some(if method.is_mut { "&mut self.state" } else { "&self.state" })),
            };
        }
        items += "}\n";
    }
    let new = format!("        fn new<{declared}>({first}: S{parameters}) -> Self {{ {new}{name} {{ state{}, of: rt::marker::PhantomData{values} }}) }}\n", if first == "state" { String::new() } else { format!(": {first}") });
    Implemented { items, new }
}

fn is_io_error<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let krate = |item: DefId| tcx.crate_name(item.krate);
    ty.ty_adt_def().is_some_and(|adt| krate(adt.did()) == sym::std && tcx.item_name(adt.did()).as_str() == "Error" && tcx.item_name(tcx.parent(adt.did())).as_str() == "error")
}
