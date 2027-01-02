//! Which functions return a future, and which of them can go on by themselves.

use super::{closures, names};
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
    /// moves between the threads of the runtime if all of it can.
    pub fn start(
        &self,
        item: DefId,
        owner: Option<&ExposedType>,
        signature: FnSig<'tcx>,
        output: Ty<'tcx>,
        function: &Function,
    ) -> Result<Start, String> {
        let spawn =
            self.runtime.spawn.clone().ok_or("the crate has no function that is marked `#[blood::spawn]`")?;
        if let Some(keep) = function.keeps.first() {
            return Err(format!(
                "`{}` can keep what it is given in the call, which would have to outlive that",
                function.parameters[keep.parameter].0
            ));
        }
        let (lent, taken, kept) = self.parameters_to_start(signature, function)?;
        let name = format!("start_{}", function.name);
        if self.is_name_taken(owner, &name) {
            return Err(format!("the crate has a function `{name}` already"));
        }
        let start = Start {
            spawn,
            type_name: names::type_name(function),
            symbol: self.symbol_beside(function, "start_"),
            wait: self.symbol_beside(function, "wait_"),
            lent,
            taken,
            local: !kept.is_empty() || !self.is_send(item, signature, output, function),
            kept,
        };
        self.check_made(&closures::started(function, &start).parameters, &function.elements)?;
        Ok(start)
    }

    /// Whether all of it can go to another thread.
    fn is_send(&self, item: DefId, signature: FnSig<'tcx>, output: Ty<'tcx>, function: &Function) -> bool {
        let tcx = self.tcx;
        // With the function's own lifetimes, about which nothing is known: what is `Send` for some of them only is not
        // for those of the operation.
        let send = tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library");
        let env = known_to_be_send(tcx, TypingEnv::non_body_analysis(tcx, item), &function.generics);
        let parameters = signature.inputs().iter().take(function.parameters.len());
        parameters.chain([&output, &signature.output()]).all(|ty| generic::implements(tcx, env, send, *ty))
    }
}
