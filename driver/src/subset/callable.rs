//! Whether the wrappers may call a function at all.

use super::Care;
use crate::reasons;
use rustc_hir::def_id::DefId;
use rustc_middle::middle::codegen_fn_attrs::TargetFeatureKind;
use rustc_middle::middle::stability::EvalResult;
use rustc_middle::ty::{FnSig, TyCtxt};
use rustc_span::DUMMY_SP;
use rustc_target::spec::Arch;

pub fn check_stable(tcx: TyCtxt<'_>, item: DefId) -> Result<(), String> {
    if let EvalResult::Deny { feature, is_soft: false, .. } = tcx.eval_stability(item, None, DUMMY_SP, None) {
        return Err(format!("unstable: it needs the feature `{feature}`"));
    }
    Ok(())
}

/// What a call asks for.
pub fn care<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, signature: FnSig<'tcx>) -> Result<Care, String> {
    let attributes = tcx.codegen_fn_attrs(item);
    let of_itself = attributes.target_features.iter().filter(|f| f.kind == TargetFeatureKind::Enabled);
    let features: Vec<_> = of_itself.map(|f| f.name.to_string()).collect();
    let finds = match tcx.sess.target.arch {
        Arch::X86 | Arch::X86_64 => Some("is_x86_feature_detected"),
        Arch::AArch64 => Some("is_aarch64_feature_detected"),
        // A module that asks for more than the engine has is refused as a whole.
        Arch::Wasm32 | Arch::Wasm64 => None,
        _ if features.is_empty() => None,
        _ => return Err("it needs a feature of the processor, and nothing finds out on this target whether that is there".into()),
    };
    // A safe one is `unsafe` only for whoever does not have its features.
    let is_unsafe = signature.safety.is_unsafe() && !attributes.safe_target_features;
    // Whoever writes a bridge has read what the function asks for, and nobody has for an import.
    if is_unsafe && reasons::is_import() {
        return Err(reasons::UNSAFE.into());
    }
    Ok(Care { is_unsafe, features: finds.filter(|_| !features.is_empty()).map(|finds| (finds, features)) })
}
