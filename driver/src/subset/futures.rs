//! Functions that return a future: what it gives, whether it can go on by itself, and the two functions of the
//! crate that run futures.
//!
//! The crate brings the runtime, because the driver cannot know which one its futures need:
//!
//! ```text
//! #[blood::block_on] fn block_on<F: Future>(future: F) -> F::Output
//! #[blood::spawn]    fn spawn<F: Future<Output = ()> + Send + 'static>(future: F)
//! #[blood::enter]    fn enter()
//! ```
//!
//! The last one is for functions that are not `async` and still use the runtime, such as tokio's `UnixListener::bind`
//! and `interval`: each such call, and each drop of an object, runs it first. Nothing in a signature says which ones
//! need it. With it, an operation has begun when Blood gets it: see [`crate::operations`].

use super::{Collector, Crate, ExposedType, Function, Object, Shape, Skipped, Start, values};
use crate::borrows;
use crate::generic;
use crate::marks::Marked;
use rustc_hir::LangItem;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::mir::{self, StatementKind, TerminatorKind};
use rustc_middle::ty::{self, FnSig, Ty, TyCtxt, TypingEnv};
use rustc_span::{DUMMY_SP, sym};
use rustc_trait_selection::traits::{ObligationCause, ObligationCtxt};
use std::collections::HashSet;

/// The paths of the marked functions.
#[derive(Default)]
pub struct Runtime {
    block_on: Option<String>,
    spawn: Option<String>,
    pub enter: Option<String>,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Reports a marked function that is not of the one form that the wrappers can call.
    pub fn check_runtime(&mut self, marked: &Marked) {
        for (item, mark) in [(marked.block_on, "block_on"), (marked.spawn, "spawn"), (marked.enter, "enter")]
        {
            let Some(item) = item else { continue };
            let (name, path) = (self.tcx.item_name(item), self.paths.get(&item).cloned());
            let form = match mark {
                "block_on" => format!("fn {name}<F: Future>(future: F) -> F::Output"),
                "enter" => format!("fn {name}()"),
                _ => format!("fn {name}<F: Future<Output = ()> + Send + 'static>(future: F)"),
            };
            let fits = if mark == "enter" {
                is_plain_call(self.tcx, item)
            } else {
                runs_any_future(self.tcx, item, mark == "spawn")
            };
            if !fits {
                let message = format!("is marked `blood::{mark}`, so it has to be `{form}`");
                self.error(self.tcx.def_span(item), name.as_str(), &message);
            } else if path.is_none() {
                let message = "cannot be named from the crate root: make its module public or re-export it";
                self.error(self.tcx.def_span(item), name.as_str(), message);
            } else if mark == "enter" {
                self.check_enter(item);
            }
            match mark {
                "block_on" => self.runtime.block_on = path,
                "enter" => self.runtime.enter = path,
                _ => self.runtime.spawn = path,
            }
        }
    }

    /// Looks for the two ways to write one that enters nothing, which show only when the first operation panics.
    fn check_enter(&self, item: DefId) {
        let tcx = self.tcx;
        let (name, body) = (tcx.item_name(item), tcx.optimized_mir(item));
        let blocks = body.basic_blocks.iter();
        let is_nothing = |statement: &mir::Statement<'_>| {
            matches!(
                statement.kind,
                StatementKind::Nop | StatementKind::StorageLive(_) | StatementKind::StorageDead(_)
            )
        };
        if blocks.clone().all(|block| {
            matches!(block.terminator().kind, TerminatorKind::Return | TerminatorKind::Goto { .. })
                && block.statements.iter().all(is_nothing)
        }) {
            let message = "is marked `blood::enter` and does nothing: after it, the thread has to be inside the runtime, as \
                           `std::mem::forget(RUNTIME.enter())` leaves it with tokio";
            self.error(tcx.def_span(item), name.as_str(), message);
        }
        for block in blocks {
            let TerminatorKind::Drop { place, .. } = block.terminator().kind else { continue };
            let ty = place.ty(body, tcx).ty;
            // A guard borrows from what it is a guard of.
            if ty.walk().any(|part| part.as_region().is_some()) {
                let message = format!(
                    "`{name}` is marked `blood::enter` and drops a `{ty}`. If that is what keeps the thread inside the runtime, \
                     the thread is outside again: give it to `std::mem::forget`, once for each thread"
                );
                tcx.dcx().span_warn(block.terminator().source_info.span, message);
            }
        }
    }

    /// What the function gives in the end if it returns `ty`, a future. A future that is exposed as an object is one.
    pub fn future_output(&self, item: DefId, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        if self.exposed_as(ty).is_some() {
            return None;
        }
        let env = TypingEnv::non_body_analysis(tcx, item);
        if !generic::implements(tcx, env, tcx.require_lang_item(LangItem::Future, DUMMY_SP), ty) {
            return None;
        }
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(env);
        let ocx = ObligationCtxt::new(&infcx);
        let output = Ty::new_projection(tcx, tcx.require_lang_item(LangItem::FutureOutput, DUMMY_SP), [ty]);
        let output = ocx.normalize(&ObligationCause::dummy(), env, output);
        let solved = ocx.evaluate_obligations_error_on_ambiguity().is_empty()
            && ocx.resolve_regions(CRATE_DEF_ID, env, []).is_empty();
        // The lifetimes in it say what the result borrows from.
        solved.then(|| infcx.fully_resolve(output).ok()).flatten()
    }

    /// The path of the function that runs a future to its end.
    pub fn block_on(&self) -> Result<String, String> {
        if !self.tcx.sess.edition().at_least_rust_2018() {
            return Err("it returns a future, which needs edition 2018 or later".into());
        }
        let why = "it is `async` or returns a future, and the crate does not say how to run one: mark a function \
                   `#[blood::block_on] fn block_on<F: Future>(future: F) -> F::Output` that hands it to your runtime";
        self.runtime.block_on.clone().ok_or(why.into())
    }

    /// How to start the function without waiting for it, or why Blood cannot. The operation outlives the call, and
    /// moves between the threads of the runtime.
    pub fn start(
        &self,
        item: DefId,
        owner: Option<&ExposedType>,
        signature: FnSig<'tcx>,
        output: Ty<'tcx>,
        function: &Function,
    ) -> Result<Start, String> {
        let tcx = self.tcx;
        let spawn =
            self.runtime.spawn.clone().ok_or("the crate has no function that is marked `#[blood::spawn]`")?;
        if let Some(made) = function.elements.iter().find(|e| e.is_made()) {
            return Err(format!(
                "it may make a `{}` by itself, and Rust only knows how to for as long as a call lasts",
                made.name
            ));
        }
        if let Some(source) = function.borrows.iter().flatten().next() {
            return Err(format!(
                "its result borrows from `{}`: only a result that owns its data outlives the call",
                function.parameters[source.parameter].0
            ));
        }
        let (mut lent, mut given_away) = (Vec::new(), Vec::new());
        for (i, (name, shape)) in function.parameters.iter().enumerate() {
            let shape = shape.optional().unwrap_or(shape);
            // A call that waits polls the future on the caller's thread until it is done, so it may have the closure.
            if let Shape::Closure(closure) = shape
                && closure.kept.is_none()
            {
                return Err(format!(
                    "`{name}` is a closure that Blood lends until the call ends: ask for `Send + 'static`, and Blood \
                     gives one away"
                ));
            }
            let ty = match signature.inputs()[i].kind() {
                ty::Adt(adt, args) if self.is_option(*adt) => args.type_at(0),
                _ => signature.inputs()[i],
            };
            if shape.changed_buffer().is_some() {
                return Err(format!(
                    "`{name}` is a list or a text that Rust makes longer, and Blood gets it back at the end of a call: \
                     start a function that fills a `&mut [u8]`, or one that returns what it has read"
                ));
            }
            // Rust has their bits, and gives them back when the call ends.
            let lends_values = match shape {
                Shape::Slice { element, .. } => element.holds_element(),
                Shape::Ref { to, .. } => matches!(**to, Shape::Values { .. }),
                _ => false,
            };
            if lends_values {
                return Err(format!(
                    "`{name}` lends values that stay Blood's: take a `Vec` of them by value to start it"
                ));
            }
            // Not even one with a drop is copied: it is lent as its bits.
            if let Shape::Ref { to, .. } = shape
                && to.holds_element()
            {
                return Err(format!("`{name}` is a value that stays Blood's: take it by value to start it"));
            }
            // The wrapper makes these, and nothing in them borrows.
            if let Shape::String | Shape::Vec(_) | Shape::Nested(_) = shape {
                continue;
            }
            // What a reference leads to is lent or copied, but nothing below that is.
            let target = match ty.kind() {
                ty::Ref(_, target, _) => *target,
                _ => ty,
            };
            if !borrows::lifetimes(tcx, target).is_empty() {
                return Err(format!(
                    "`{name}` holds a borrow of its own, which would have to outlive the call"
                ));
            }
            match shape {
                Shape::Slice { mutable: true, .. } => given_away.push(i),
                Shape::Ref { mutable: true, to } => match &**to {
                    Shape::Object(Object { drop_symbol: Some(_), .. }) => given_away.push(i),
                    _ => {
                        return Err(format!(
                            "`{name}` is a `&mut` of a `Copy` value, which has no place of its own in Blood: take it by \
                             value to start it"
                        ));
                    }
                },
                _ => {}
            }
            // A `Copy` value is lent as a temporary copy, so the operation gets one of its own.
            if let Shape::Ref { mutable: false, to } = shape
                && let Shape::Object(Object { drop_symbol: Some(_), .. }) = **to
            {
                lent.push(i);
            }
        }
        // With the function's own lifetimes, about which nothing is known: what is `Send` for some of them only is not
        // for those of the operation.
        let send = tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library");
        let env = values::known_to_be_send(tcx, TypingEnv::non_body_analysis(tcx, item), &function.generics);
        let is_send = |ty| generic::implements(tcx, env, send, ty);
        for ((name, _), ty) in function.parameters.iter().zip(signature.inputs()) {
            if !is_send(*ty) {
                return Err(format!("`{name}` cannot go to another thread: `{ty}` is not `Send`"));
            }
        }
        if !is_send(output) {
            return Err(format!("its result cannot come from another thread: `{output}` is not `Send`"));
        }
        if !is_send(signature.output()) {
            return Err("its future is not `Send`, so the runtime cannot move it between threads".into());
        }

        let name = format!("start_{}", function.name);
        let taken = match owner {
            Some(owner) => {
                let impls = tcx.inherent_impls(owner.item).iter();
                impls
                    .flat_map(|i| tcx.associated_items(*i).in_definition_order())
                    .any(|other| other.opt_name().is_some_and(|other| other.as_str() == name))
            }
            None => self.functions.iter().any(|f| f.name.as_str() == name),
        };
        if taken {
            return Err(format!("the crate has a function `{name}` already"));
        }
        let parts = function.owner.iter().map(String::as_str).chain(function.name.split('_'));
        let type_name = parts.fold("Started".to_string(), |name, part| {
            let mut letters = part.chars();
            letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).fold(
                name,
                |mut name, c| {
                    name.push(c);
                    name
                },
            )
        });
        let of = function.symbol.strip_prefix(&format!("{}__", self.prefix)).expect("starts so");
        Ok(Start {
            spawn,
            type_name,
            // No function or type has a name that starts with a digit, so none can have such a symbol.
            symbol: format!("{}__0start_{of}", self.prefix),
            wait: format!("{}__0wait_{of}", self.prefix),
            lent,
            taken: given_away,
        })
    }
}

/// Leaves out each start whose type would have a name that is taken.
pub fn check_names(krate: &mut Crate) {
    let mut names: HashSet<String> = krate.types.iter().filter_map(super::type_name).collect();
    for f in &mut krate.functions {
        let name = start_name(f);
        let Some(awaited) = &mut f.awaited else { continue };
        if let Some(start) = &awaited.start
            && !names.insert(start.type_name.clone())
        {
            let reason = format!("its type would be the second one named `{}`", start.type_name);
            krate.skipped.push(Skipped { item: name, reason });
            awaited.start = None;
        }
    }
}

pub fn start_name(f: &Function) -> String {
    let owner = f.owner.as_ref().map(|owner| format!("{owner}::")).unwrap_or_default();
    format!("{owner}start_{}", f.name)
}

/// Whether the function takes nothing and gives nothing.
fn is_plain_call(tcx: TyCtxt<'_>, item: DefId) -> bool {
    let signature = tcx.fn_sig(item).instantiate_identity().skip_binder();
    tcx.generics_of(item).own_params.is_empty()
        && signature.inputs().is_empty()
        && signature.output().is_unit()
        && signature.safety.is_safe()
}

/// Whether the function takes a future of any type, and asks no more of it than the wrappers can promise.
fn runs_any_future<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, spawns: bool) -> bool {
    let generics = tcx.generics_of(item);
    let [ty::GenericParamDef { kind: ty::GenericParamDefKind::Type { .. }, index, name, .. }] =
        generics.own_params[..]
    else {
        return false;
    };
    let future = Ty::new_param(tcx, index, name);
    let signature = tcx.fn_sig(item).instantiate_identity().skip_binder();
    let output = |ty: Ty<'tcx>| match ty.kind() {
        ty::Alias(ty::Projection, output) => {
            tcx.is_lang_item(output.def_id, LangItem::FutureOutput) && output.self_ty() == future
        }
        _ => false,
    };
    let gives = if spawns { signature.output().is_unit() } else { output(signature.output()) };
    let send = tcx.get_diagnostic_item(sym::Send);
    let predicates = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
    let mut promised = predicates.iter().map(|clause| match clause.kind().skip_binder() {
        ty::ClauseKind::Trait(bound) => {
            let of = bound.def_id();
            tcx.is_lang_item(of, LangItem::Sized)
                || tcx.is_lang_item(of, LangItem::Future)
                || spawns && Some(of) == send
        }
        ty::ClauseKind::TypeOutlives(bound) => spawns && bound.0 == future && bound.1.is_static(),
        ty::ClauseKind::Projection(bound) => spawns && bound.term.as_type().is_some_and(|ty| ty.is_unit()),
        _ => false,
    });
    signature.inputs() == [future] && gives && signature.safety.is_safe() && promised.all(|yes| yes)
}
