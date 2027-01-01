//! Which functions return a future, and which of them can go on by themselves.

use super::names;
use crate::generic;
use crate::kinds::serde::take::known_to_be_send;
use crate::marks::ExposedType;
use crate::subset::{Collector, Function, Start};
use rustc_hir::LangItem;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{FnSig, Ty, TypingEnv};
use rustc_span::{DUMMY_SP, sym};
use rustc_trait_selection::traits::{ObligationCause, ObligationCtxt};

impl<'tcx> Collector<'_, 'tcx> {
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
        let (lent, taken) = self.parameters_to_start(signature, function)?;
        self.check_send(item, signature, output, function)?;
        let name = format!("start_{}", function.name);
        if self.is_name_taken(owner, &name) {
            return Err(format!("the crate has a function `{name}` already"));
        }
        let of = function.symbol.strip_prefix(&format!("{}__", self.prefix)).expect("starts so");
        Ok(Start {
            spawn,
            type_name: names::type_name(function),
            // No function or type has a name that starts with a digit, so none can have such a symbol.
            symbol: format!("{}__0start_{of}", self.prefix),
            wait: format!("{}__0wait_{of}", self.prefix),
            lent,
            taken,
        })
    }

    /// Refuses what cannot go to another thread.
    fn check_send(
        &self,
        item: DefId,
        signature: FnSig<'tcx>,
        output: Ty<'tcx>,
        function: &Function,
    ) -> Result<(), String> {
        let tcx = self.tcx;
        // With the function's own lifetimes, about which nothing is known: what is `Send` for some of them only is not
        // for those of the operation.
        let send = tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library");
        let env = known_to_be_send(tcx, TypingEnv::non_body_analysis(tcx, item), &function.generics);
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
        Ok(())
    }
}
