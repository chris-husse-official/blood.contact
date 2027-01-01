//! The functions of the crate that run futures.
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
//! need it. With it, an operation has begun when Blood gets it: see [`super::runtime`].

use crate::marks::Marked;
use crate::subset::Collector;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{self, StatementKind, TerminatorKind};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::sym;

/// The paths of the marked functions.
#[derive(Default)]
pub struct Runtime {
    pub(super) block_on: Option<String>,
    pub(super) spawn: Option<String>,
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

    /// The path of the function that runs a future to its end.
    pub fn block_on(&self) -> Result<String, String> {
        if !self.tcx.sess.edition().at_least_rust_2018() {
            return Err("it returns a future, which needs edition 2018 or later".into());
        }
        let why = "it is `async` or returns a future, and the crate does not say how to run one: mark a function \
                   `#[blood::block_on] fn block_on<F: Future>(future: F) -> F::Output` that hands it to your runtime";
        self.runtime.block_on.clone().ok_or(why.into())
    }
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
