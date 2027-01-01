//! What the consumer crate exposes: describes each marked item, or refuses it.
//!
//! The description holds no compiler types, so it outlives the analysis run.

mod chosen;
pub mod closures;
mod collector;
pub use crate::kinds::data;
mod description;
mod elements;
mod fills;
mod futures;
mod instances;
mod leads;
mod paths;
mod positions;
pub mod recognise;
mod refusal;
mod returned;
mod shape;
mod types;
use crate::kinds::serde::take as values;

pub use self::collector::Collector;
pub use crate::kinds::data::{Data, Definition, Foreign, Nested, Passed};
pub use self::description::{Awaited, Crate, Function, Skipped, Start};
pub use self::paths::{object_path, path_of, paths_from_root, spelled};
pub use self::refusal::*;
pub use self::shape::{Field, Object, Plain, PlainKind, Shape, Variant, is_given, plain_parts, type_name};
pub use crate::kinds::scalar::take::{is_loose, scalar};
pub use crate::kinds::serde::take::Value;

use self::instances::{Of, Offered};
use crate::borrows;
use crate::closures as calls;
use crate::erased;
use crate::exact;
use crate::generic;
use crate::kinds::array::take::{OneByOne, one_by_one};
use crate::kinds::parts::take as parts;
use crate::marks::{self, ExposedFunction, ExposedType, Methods, Pointer};
use crate::traits::{self, Method, TraitMethod};
use rustc_ast::expand::allocator::AllocatorKind;
use rustc_hir::def_id::{DefId, LOCAL_CRATE};
use rustc_middle::middle::stability::EvalResult;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{DUMMY_SP, Symbol};
use rustc_target::spec::Os;
use std::collections::{BTreeMap, BTreeSet};

/// Which function of a type or of a module is described.
enum Called<'a> {
    /// One that the type has by itself or from a trait that its mark names.
    Method { name: Symbol, of: Of },
    ByTrait(&'a TraitMethod),
    Free(&'a ExposedFunction),
}

/// Describes the crate. Everything that cannot cross is reported as a compile error, or as skipped if the
/// mark allows that.
pub fn collect(tcx: TyCtxt<'_>) -> Crate {
    let mut marked = marks::collect(tcx);
    tcx.dcx().abort_if_errors();
    let mut paths = paths_from_root(tcx);
    let mut generic_data = data::Generics::new();
    for item in Collector::new(tcx, paths.clone(), &marked, data::Generics::new()).reached_types() {
        if tcx.generics_of(item).is_empty() {
            let holder = marked.types.iter().find(|t| t.is_data).expect("one that reaches it");
            let (name, span) = (tcx.item_name(item), holder.span);
            paths.entry(item).or_insert_with(|| path_of(tcx, item));
            marked.types.push(ExposedType {
                item,
                pointer: None,
                alias: None,
                name,
                span,
                methods: Methods::None,
                traits: Vec::new(),
                elements: Vec::new(),
                with: Vec::new(),
                is_exact: false,
                is_data: false,
            });
        } else {
            generic_data.insert(item);
        }
    }
    tcx.dcx().abort_if_errors();
    let mut collector = Collector::new(tcx, paths, &marked, generic_data);
    collector.check_runtime(&marked);
    collector.check_stand_ins();
    collector.check_with(&marked.types, &marked.functions);
    // In this order because each step relies on what the one before has checked.
    marked.types.iter().enumerate().for_each(|(i, _)| collector.check_type(i));
    tcx.dcx().abort_if_errors();
    marked.types.iter().for_each(|t| collector.set_elements(t));
    tcx.dcx().abort_if_errors();
    collector.find_takers();
    let mut types: Vec<_> = marked.types.iter().filter_map(|t| collector.exposed_type(t)).collect();
    tcx.dcx().abort_if_errors();
    let mut functions = Vec::new();
    for t in &marked.types {
        functions.extend(collector.methods(t));
    }
    for f in &marked.functions {
        let item = f.item;
        // Serde says itself what each type parameter is.
        let args = if collector.asks_serde(item) {
            collector.scope = Vec::new();
            Ok(ty::GenericArgs::identity_for_item(tcx, item))
        } else {
            let args = collector.function_arguments(item, &collector.choice_of(f));
            let args = args.map_err(|why| f.with.first().map_or(why, |with| collector.why_not_with(with)));
            collector.scope = args.as_ref().map_or(vec![], |args| collector.parameters_of(f, args));
            args
        };
        match args.and_then(|args| collector.function((item, args), None, Called::Free(f))) {
            Ok(function) => functions.push(function),
            Err(why) => {
                let message = format!("cannot be exposed: {why}. Change the function, or remove its mark");
                collector.error(f.span, &tcx.def_path_str(item), &message);
            }
        }
    }
    let messages = functions.iter().filter_map(|f: &Function| match &f.error {
        Some(message @ Shape::Message { name, .. }) => Some((name, message.clone())),
        _ => None,
    });
    types.extend(messages.collect::<BTreeMap<_, _>>().into_values());
    let generic = collector.generic_definitions(&types);
    types.extend(generic.into_iter().map(Shape::Definition));
    // No function or type has a name that starts with a digit, so none can have the symbols that are made here.
    let lent: BTreeSet<_> = functions
        .iter()
        .flat_map(Function::handed)
        .filter_map(|s| Some(s.lent_mut()?.name.clone()))
        .collect();
    for f in &mut functions {
        if let Some((name, Shape::Ref { mutable: true, to })) = f.parameters.first()
            && let ("self", Shape::Object(object)) = (name.as_str(), &**to)
            && lent.contains(&object.name)
        {
            let item = f.symbol.strip_prefix(&collector.prefix).expect("every symbol starts with it");
            f.lent_symbol = Some(format!("{}__0lent{item}", collector.prefix));
        }
    }
    let is_unix = tcx.sess.target.families.iter().any(|f| f == "unix");
    let is_wasm = tcx.sess.target.is_like_wasm;
    let mut krate = Crate {
        name: tcx.crate_name(LOCAL_CRATE).to_string(),
        target: tcx.sess.opts.target_triple.tuple().to_string(),
        uses_malloc: (is_unix || is_wasm) && tcx.allocator_kind(()) != Some(AllocatorKind::Global),
        // WASI has a C library, and Rust uses its `malloc`.
        needs_allocator: is_wasm && tcx.sess.target.os == Os::Unknown,
        types,
        functions,
        helpers: Vec::new(),
        data: collector.definitions(),
        foreign: collector.foreign(),
        skipped: collector.skipped,
        serde: collector.serde,
        exact: collector.exact,
        enter: collector.runtime.enter,
    };
    futures::check_names(&mut krate);
    exact::settle(&mut krate, &marked.types);
    krate.helpers = calls::helpers(&collector.prefix, &mut krate.functions);
    krate.find_recursive();
    krate
}

/// Whether the method or the `impl` it stands in is `#[doc(hidden)]`.
fn is_hidden(tcx: TyCtxt<'_>, method: DefId) -> bool {
    tcx.is_doc_hidden(method) || tcx.is_doc_hidden(tcx.parent(method))
}

impl<'a, 'tcx> Collector<'a, 'tcx> {
    // ---- types

    // ---- functions

    pub fn methods(&mut self, t: &ExposedType) -> Vec<Function> {
        if let Methods::None = t.methods {
            return Vec::new();
        }
        if let Some(functions) = self.methods_of_closure(t) {
            return functions;
        }
        let tcx = self.tcx;
        let mut methods = self.own_methods(t);
        for mut some in self.methods_of_traits(t) {
            let of = tcx.parent(some.method.def_id);
            let is_taken = |name| methods.iter().any(|m: &Offered<'_>| m.name == name && tcx.parent(m.method.def_id) != of);
            if is_taken(some.name) {
                some.name = Symbol::intern(&format!("{}_", some.name));
            }
            if is_taken(some.name) {
                let reason = format!(
                    "`{}` has it, and the type has a method of its own, or of an earlier trait, with that name",
                    tcx.item_name(of)
                );
                self.skipped.push(Skipped { item: format!("{}::{}", t.name, some.name), reason });
            } else {
                methods.push(some);
            }
        }
        self.scope = t.elements.clone();
        let is_plain = !self.objects.contains_key(&self.erased(t.ty(tcx)));
        let of_traits: Vec<_> = (traits::METHODS.iter())
            .filter(|m| m.for_plain || !is_plain)
            .filter_map(|m| Some((m, m.find(tcx, t)?)))
            // A `Copy` type is copied in Blood itself.
            .filter(|(m, _)| {
                m.name != "duplicate" || self.objects[&self.erased(t.ty(tcx))].drop_symbol.is_some()
            })
            .collect();
        if let Methods::Listed(names) = &t.methods {
            let has = |name: Symbol| {
                methods.iter().any(|m| m.name == name)
                    || of_traits.iter().any(|(m, _)| m.name == name.as_str())
            };
            for name in names.iter().filter(|n| !has(n.name)) {
                let message = format!(
                    "has no public method `{name}`, neither of its own nor from a trait that Blood knows. For a \
                     method of another trait, name that: `traits = [Trait]`"
                );
                self.error(name.span, t.name.as_str(), &message);
            }
        }

        let no_self = self.why_no_self(t);
        let (mut functions, mut left_out) = (Vec::new(), Vec::new());
        for (of_trait, implemented) in of_traits {
            let item = format!("{}::{}", t.name, of_trait.name);
            let listed = match &t.methods {
                Methods::Listed(names) => match names.iter().find(|n| n.name.as_str() == of_trait.name) {
                    Some(name) => Some(name.span),
                    None => {
                        self.skipped.push(Skipped { item, reason: NOT_LISTED.into() });
                        continue;
                    }
                },
                _ => None,
            };
            if methods.iter().any(|m| m.name.as_str() == of_trait.name) {
                // Then this is the one that the list means, too.
                let reason = "the type has a method of its own with the name of this one from a trait".into();
                self.skipped.push(Skipped { item, reason });
                continue;
            }
            let function = implemented.and_then(|implemented| {
                let has_self = tcx.associated_item(implemented.0).is_method();
                match no_self.as_ref().filter(|_| has_self) {
                    Some(why) => Err(why.clone()),
                    None => self.function(implemented, Some(t), Called::ByTrait(of_trait)),
                }
            });
            match (function, listed) {
                (Ok(function), _) => functions.push(function),
                (Err(why), Some(span)) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. Take it out of `methods`"));
                }
                (Err(reason), None) => self.skipped.push(Skipped { item, reason }),
            }
        }
        let names: Vec<Symbol> = methods.iter().map(|some| some.name).collect();
        for (i, Offered { method, args, name, of }) in methods.into_iter().enumerate() {
            // The same for a value and for a borrow of it, say: the first one that can cross.
            if i > 0 && names[i - 1] == name && functions.last().is_some_and(|f: &Function| f.name == name.as_str()) {
                continue;
            }
            let is_last = names.get(i + 1) != Some(&name);
            let no_self = no_self.as_ref().filter(|_| method.is_method());
            let item = format!("{}::{name}", t.name);
            // Where to report a method that has to cross, and what to do about it.
            let with = t.with.iter().find(|with| {
                method.name() == with.method.name && (name == with.method.name || name == with.name())
            });
            let args = args.map_err(|why| with.map_or(why, |with| self.why_not_with(with)));
            let required = match &t.methods {
                _ if with.is_some() => with.map(|with| (with.method.span, "Take it out of `with`")),
                Methods::All if marks::is_marked(tcx, method.def_id, "skip") => {
                    self.skipped.push(Skipped { item, reason: "marked `blood::skip`".into() });
                    continue;
                }
                Methods::All => {
                    let fix = "Change the method, or skip it with `#[blood::skip]`";
                    Some((tcx.def_span(method.def_id), fix))
                }
                Methods::Possible if is_hidden(tcx, method.def_id) => {
                    let reason = "the crate hides it from its documentation".into();
                    left_out.push(Skipped { item, reason });
                    continue;
                }
                Methods::Possible | Methods::None => None,
                Methods::Listed(names) => match names.iter().find(|n| n.name == name) {
                    Some(name) => {
                        let fix =
                            "Take it out of `methods`, and write a free function around it if Blood needs it";
                        Some((name.span, fix))
                    }
                    None => {
                        self.skipped.push(Skipped { item, reason: NOT_LISTED.into() });
                        continue;
                    }
                },
            };
            let function = match no_self {
                Some(why) => Err(why.clone()),
                None => {
                    let is_serde = self.asks_serde(method.def_id);
                    let function = args.and_then(|args| {
                        // Its own type parameters come after those of the type.
                        if !is_serde {
                            let own = erased::new_parameters(tcx, method.def_id, args, t.elements.len());
                            self.scope.extend(own);
                        }
                        self.function((method.def_id, args), Some(t), Called::Method { name, of })
                    });
                    self.scope = t.elements.clone();
                    function
                }
            };
            match (function, required) {
                (Ok(function), _) => functions.push(function),
                (Err(_), _) if !is_last => {}
                (Err(why), Some((span, fix))) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. {fix}"));
                }
                (Err(reason), None) => left_out.push(Skipped { item, reason }),
            }
        }
        if !left_out.is_empty() {
            let message = format!("Blood does not get these methods of `{}`", t.name);
            let mut note = tcx.dcx().struct_span_note(t.span, message);
            left_out.iter().for_each(|s| {
                note.note(format!("`{}`: {}", s.item, s.reason));
            });
            note.emit();
        }
        self.skipped.extend(left_out);
        functions
    }

    /// Why a method of the type that takes `self` has to be asked for by name.
    pub fn why_no_self(&self, t: &ExposedType) -> Option<String> {
        let ty = t.ty(self.tcx);
        let is_possible = matches!(t.methods, Methods::Possible);
        if !is_possible || self.is_fixed_size(ty) || self.objects.contains_key(&self.erased(ty)) {
            return None;
        }
        Some(format!(
            "`{}` is data that Blood holds itself, so each call sends all of it to Rust: list the method in `methods` \
             if that is wanted",
            t.name
        ))
    }

    /// Describes a method of `owner` or a free function, or says why it cannot cross. For a method that `owner` has
    /// from a trait, `item` is the one in the `impl`.
    pub fn function(
        &mut self,
        method: Method<'tcx>,
        owner: Option<&ExposedType>,
        called: Called<'_>,
    ) -> Result<Function, String> {
        self.described(method, owner, called).map_err(|why| erased::readable(why, &self.scope))
    }

    pub fn described(
        &mut self,
        (item, args): Method<'tcx>,
        owner: Option<&ExposedType>,
        called: Called<'_>,
    ) -> Result<Function, String> {
        let tcx = self.tcx;
        let (of_trait, free, self_is) = match called {
            Called::ByTrait(of) => (Some(of), None, Of { by: "", is_behind: false }),
            Called::Free(free) => (None, Some(free), Of { by: "", is_behind: false }),
            Called::Method { of, .. } => (None, None, of),
        };
        let ident = tcx.opt_item_ident(item).expect("a function has a name");
        let bare_name = match called {
            Called::ByTrait(m) => Symbol::intern(m.name),
            Called::Free(free) => free.name,
            Called::Method { name, .. } => name,
        };
        if let EvalResult::Deny { feature, is_soft: false, .. } =
            tcx.eval_stability(item, None, DUMMY_SP, None)
        {
            return Err(format!("unstable: it needs the feature `{feature}`"));
        }
        let generics = tcx.generics_of(item);
        let of_alias = owner.is_some_and(|owner| owner.alias.is_some());
        let is_generic = generics.requires_monomorphization(tcx);
        // For all other functions with type parameters, `args` has a type for each that stands for no closure.
        let closures = self.closure_bounds(item, args)?;
        self.values = if of_trait.is_none() && self.asks_serde(item) {
            self.values(item, &closures)?
        } else {
            Vec::new()
        };
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args));
        if signature.safety.is_unsafe() || tcx.codegen_fn_attrs(item).safe_target_features {
            return Err("unsafe to call: expose a safe free function around it".into());
        }

        let of_named = tcx.trait_of_assoc(item);
        let is_filled = of_alias || is_generic || of_named.is_some();
        let signature = match of_trait {
            Some(m) => generic::normalized(tcx, item, m.signature(tcx, signature)),
            None if is_filled => generic::normalized(tcx, item, signature),
            None => signature,
        };
        let is_method = tcx.opt_associated_item(item).is_some_and(|item| item.is_method());
        let (signature, through) = match owner.filter(|owner| owner.pointer.is_some() && is_method) {
            Some(owner) => self.through_pointer(owner, item, signature)?,
            None => (signature, ""),
        };
        let boxed = self.boxed(item, signature.output(), &closures)?;
        let signature = match &boxed {
            Some(boxed) => {
                let types: Vec<_> = signature.inputs().iter().copied().chain([boxed.output]).collect();
                ty::FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
            }
            None => signature,
        };
        let names = tcx.fn_arg_idents(item).iter().enumerate();
        let names = names.map(|(i, ident)| ident.map_or(format!("arg{i}"), |ident| ident.name.to_string()));
        let mut names: Vec<String> = names.collect();
        if of_trait.is_some_and(|of| of.name == traits::VARIANT) {
            names[0] = "self".into();
        }
        let OneByOne { signature, names, arrays } = one_by_one(self, signature, names);
        let elements = self.elements_of((item, args), of_trait.is_some(), signature, &closures)?;
        let mut parameters = Vec::new();
        for (ty, name) in signature.inputs().iter().zip(names) {
            let refused = |Refusal { ty, why }| format!("`{name}` has the type `{ty}`, which {why}");
            let shape = match self.closure(&closures, item, *ty) {
                Some(Err(why)) if why.ty != *ty => {
                    let Refusal { ty, why } = why;
                    return Err(format!("the closure `{name}` has `{ty}` in its type, which {why}"));
                }
                Some(closure) => Shape::Closure(Box::new(closure.map_err(refused)?)),
                None => self.parameter(*ty).map_err(|e| refused(self.about_value(e)))?,
            };
            parameters.push((name, shape));
        }
        self.check_made(&parameters, &elements)?;
        let future_gives = self.future_output(item, signature.output());
        let output = future_gives.unwrap_or(signature.output());
        let turned = self.turned(output);
        let (ok, error) = match *output.kind() {
            _ if turned.is_some() => turned.map(|(some, error)| (some, Some(error))).expect("it is"),
            ty::Adt(adt, args) if self.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
            _ => (output, None),
        };
        let takes_apart = of_trait.is_some_and(|of| of.name == traits::VARIANT);
        let result = if takes_apart { parts::result(self, ok, owner.expect("a method")) } else { self.result(ok) };
        let result = result.map_err(|e| if ok.is_ref() { e } else { self.about_value(e) });
        let result = result.map_err(|Refusal { ty, why }| format!("the result `{ty}` {why}"))?;
        // The error may be written as `<T as FromStr>::Err`.
        let error = error.map(|e| generic::normalized(tcx, item, e));
        let message_type = error.and_then(|e| self.named_error(e));
        let error = error.map(|e| self.error_type(item, e)).transpose()?;
        let alias = |ty| {
            let exposed = self.exposed_as(ty)?;
            let count = |alias| tcx.generics_of(alias).count() - exposed.elements.len();
            exposed.alias.map(|alias| (exposed.ty(tcx), count(alias)))
        };
        let bounds = tcx.predicates_of(item);
        // Those of the `impl` hold for every lifetime then: `generic::arguments` has seen to that, and `check_type` to
        // those of a trait that the mark names.
        let bounds = if takes_apart {
            Vec::new()
        } else if of_alias || of_named.is_some() {
            bounds.instantiate_own(tcx, args).map(|(bound, _)| bound).collect()
        } else {
            bounds.instantiate(tcx, args).predicates
        };
        let is_for_call = |bound: &ty::Clause<'tcx>| {
            let mut all = Vec::new();
            tcx.for_each_free_region(bound, |r| all.push(fills::is_for_call(r)));
            !all.is_empty() && all.into_iter().all(|is| is)
        };
        let bounds = closures.without(bounds).into_iter();
        let bounds = bounds.filter(|bound| !self.is_of_value(*bound) && !is_for_call(bound)).collect();
        borrows::check_bounds(tcx, bounds)?;
        let signature = self.without_closures(signature, output, &parameters)?;
        let known = borrows::Known::in_body(tcx, item, args, signature, output);
        let borrows = borrows::sources(&known, signature, ok, &result, &parameters, &alias)?;

        // `Self`, and the lifetimes, have no place there.
        let is_named = |p: &&ty::GenericParamDef| p.index > 0 && !matches!(p.kind, ty::GenericParamDefKind::Lifetime);
        let behind = |path: &str| match self_is.is_behind {
            true => format!("<{path} as rt::ops::Deref>::Target"),
            false => path.to_string(),
        };
        let (path, name, blood_name) = match owner {
            Some(owner) => (
                match (of_trait, of_named) {
                    (Some(m), _) => {
                        let object = self.objects.get(&self.erased(owner.ty(tcx))).map(|object| &object.path);
                        m.call(object.unwrap_or(&self.paths[&owner.named()]))
                    }
                    (None, Some(of)) => {
                        let object = self.objects.get(&self.erased(owner.ty(tcx))).map(|object| &object.path);
                        let path = object.unwrap_or(&self.paths[&owner.named()]);
                        // The arguments say which `impl` it is, or else the type of the result does.
                        let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
                        let of_arguments = |p: &ty::GenericParamDef| {
                            let mut parts = inputs.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
                            parts.any(|ty| ty.is_param(p.index))
                        };
                        let named = tcx.generics_of(of).own_params.iter().filter(is_named);
                        let named = named.map(|p| match args[p.index as usize].as_type().filter(|_| !of_arguments(p)) {
                            Some(ty) => spelled(tcx, ty).unwrap_or("_".into()),
                            None => "_".into(),
                        });
                        let more = named.collect::<Vec<_>>().join(", ");
                        let more = if more.is_empty() { more } else { format!("<{more}>") };
                        format!("<{}{} as {}{more}>::{ident}", self_is.by, behind(path), self.paths[&of])
                    }
                    _ if !owner.elements.is_empty() || self_is.is_behind => {
                        format!("<{}>::{ident}", behind(&self.objects[&self.erased(owner.ty(tcx))].path))
                    }
                    _ => format!("{}::{ident}", self.paths[&owner.named()]),
                },
                format!("{}__{bare_name}", owner.name),
                format!("{}::{bare_name}", owner.name),
            ),
            None => {
                let path = self.paths.get(&item).ok_or(
                    "it cannot be named from the crate root: make its module public or re-export it",
                )?;
                (path.clone(), bare_name.to_string(), bare_name.to_string())
            }
        };
        let path = if of_trait.is_none() { path + &erased::named_in_call(tcx, item, args, |ty| self.path_of(ty)) } else { path };
        let block_on = future_gives.map(|_| self.block_on()).transpose()?;
        // Last, because these reserve the names.
        let named_at = owner.map(|owner| owner.span).or(free.map(|free| free.span));
        let span = named_at.filter(|_| !item.is_local()).unwrap_or(tcx.def_span(item));
        let symbol = self.symbol(&name, blood_name.clone(), span)?;
        let mut function = Function {
            owner: owner.map(|o| o.name.to_string()),
            name: bare_name.to_string(),
            path,
            symbol,
            lent_symbol: None,
            generics: std::mem::take(&mut self.values),
            parameters,
            result,
            error,
            borrows,
            elements,
            awaited: None,
            around: boxed.map(|boxed| boxed.around).unwrap_or_default(),
            is_turned: turned.is_some(),
            through,
            arrays,
        };
        if let Some(block_on) = block_on {
            let start = match self.start(item, owner, signature, output, &function) {
                Ok(start) => Some(start),
                Err(reason) => {
                    self.skipped.push(Skipped { item: futures::start_name(&function), reason });
                    None
                }
            };
            function.awaited = Some(Awaited { block_on, start });
        }
        if let Some(Shape::Message { name, .. }) = &function.error {
            self.messages.entry(name.clone()).or_insert((message_type, blood_name));
        }
        Ok(function)
    }

    /// The signature of a method of what the exposed pointer `owner` leads to, as one of the pointer: with that as `self`. And
    /// what the wrapper puts in front of it to get there.
    pub fn through_pointer(
        &self,
        owner: &ExposedType,
        item: DefId,
        signature: ty::FnSig<'tcx>,
    ) -> Result<(ty::FnSig<'tcx>, &'static str), String> {
        let tcx = self.tcx;
        let named = |of| ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(of));
        let args = erased::arguments(tcx, owner.named(), |_| erased::WORDS, |p| named(p.def_id).into());
        let own = tcx.type_of(owner.named()).instantiate(tcx, args);
        let (first, rest) = signature.inputs().split_first().expect("a method has a `self`");
        let is_same = |a, b| self.erased(a) == self.erased(b);
        let (lifetime, mutability) = match *first.kind() {
            ty::Ref(lifetime, to, mutability) if is_same(to, owner.behind(own)) => (lifetime, mutability),
            // The pointer itself, or a borrow of it.
            _ if is_same(*first, own) || is_same(first.builtin_deref(true).unwrap_or(*first), own) => {
                return Ok((signature, ""));
            }
            _ => return Err(format!("its `self` is `{first}`")),
        };
        let with = |signature: ty::FnSig<'tcx>, first, rest: &[Ty<'tcx>]| {
            let types: Vec<_> = [first].into_iter().chain(rest.iter().copied()).chain([signature.output()]).collect();
            ty::FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
        };
        match (owner.pointer, *own.kind()) {
            (Some(Pointer::Ref), _) if mutability.is_mut() => Err("it needs a `&mut`".into()),
            // What it borrows stays there as long as what the pointer borrows, which outlives the pointer.
            (_, ty::Ref(outer, _, ty::Mutability::Not)) => {
                let signature = ty::fold_regions(tcx, signature, |r, _| if r == lifetime { outer } else { r });
                let for_call = ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(u32::MAX));
                Ok((with(signature, Ty::new_imm_ref(tcx, for_call, own), &signature.inputs()[1..]), "&**"))
            }
            _ => {
                let through = if mutability.is_mut() { "&mut **" } else { "&**" };
                Ok((with(signature, Ty::new_ref(tcx, lifetime, own, mutability), rest), through))
            }
        }
    }
}
