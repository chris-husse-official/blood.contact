//! Whether the wrappers may call a function at all.

use rustc_hir::def_id::DefId;
use rustc_middle::middle::stability::EvalResult;
use rustc_middle::ty::{FnSig, TyCtxt};
use rustc_span::DUMMY_SP;

pub fn check_stable(tcx: TyCtxt<'_>, item: DefId) -> Result<(), String> {
    if let EvalResult::Deny { feature, is_soft: false, .. } = tcx.eval_stability(item, None, DUMMY_SP, None) {
        return Err(format!("unstable: it needs the feature `{feature}`"));
    }
    Ok(())
}

pub fn check_safe<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, signature: FnSig<'tcx>) -> Result<(), String> {
    if signature.safety.is_unsafe() || tcx.codegen_fn_attrs(item).safe_target_features {
        return Err("unsafe to call: expose a safe free function around it".into());
    }
    Ok(())
}
