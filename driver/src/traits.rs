//! The methods that a type gets from the traits of the standard library.
//!
//! One rule for all of them: they follow from the `impl`. Whatever exposes the type exposes them with it, and a list
//! of methods names them like the type's own. One that cannot cross, or whose name a method of the type has already,
//! is recorded as skipped.

use crate::generic::{self, FOR_SOME};
use crate::marks::ExposedType;
use rustc_hir::LangItem;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::{self, FnSig, GenericArgsRef, ImplPolarity, Ty, TyCtxt, TypingEnv};
use rustc_span::{DUMMY_SP, sym};
use rustc_trait_selection::regions::InferCtxtRegionExt;
use rustc_trait_selection::traits::{ObligationCause, ObligationCtxt};
use std::collections::HashSet;

/// A method in an `impl`, and what its parameters and those of the `impl` stand for.
pub type Method<'tcx> = (DefId, GenericArgsRef<'tcx>);

/// A method that Blood gets for an `impl` of a trait.
pub struct TraitMethod {
    /// Its name in Blood.
    pub name: &'static str,
    /// The trait and the function that the wrapper calls.
    path: (&'static str, &'static str),
    /// Whether plain data gets it, too. Blood compares and copies that itself.
    pub for_plain: bool,
    /// The trait's one method without a body, which every `impl` writes.
    implemented: &'static str,
    find: fn(TyCtxt<'_>) -> Option<DefId>,
    result: Returns,
}

/// What the wrapper's call returns.
enum Returns {
    /// The same as the `impl`'s method, which it calls.
    Same,
    /// Another type, for a call that takes only the first parameter.
    Text,
    Hash,
}

pub const METHODS: [TraitMethod; 8] = [
    TraitMethod {
        name: "next",
        path: ("rt::iter::Iterator", "next"),
        for_plain: false,
        implemented: "next",
        find: |tcx| tcx.get_diagnostic_item(sym::Iterator),
        result: Returns::Same,
    },
    TraitMethod {
        name: "to_string",
        path: ("rt::string::ToString", "to_string"),
        for_plain: true,
        implemented: "fmt",
        find: |tcx| tcx.get_diagnostic_item(sym::Display),
        result: Returns::Text,
    },
    // Blood keeps the name `clone` for its own, bit by bit.
    TraitMethod {
        name: "duplicate",
        path: ("rt::clone::Clone", "clone"),
        for_plain: false,
        implemented: "clone",
        find: |tcx| tcx.lang_items().clone_trait(),
        result: Returns::Same,
    },
    TraitMethod {
        name: "eq",
        path: ("rt::cmp::PartialEq", "eq"),
        for_plain: false,
        implemented: "eq",
        find: |tcx| tcx.lang_items().eq_trait(),
        result: Returns::Same,
    },
    TraitMethod {
        name: "cmp",
        path: ("rt::cmp::Ord", "cmp"),
        for_plain: false,
        implemented: "cmp",
        find: |tcx| tcx.get_diagnostic_item(sym::Ord),
        result: Returns::Same,
    },
    TraitMethod {
        name: "hash",
        path: ("", "hash_of"),
        for_plain: false,
        implemented: "hash",
        find: |tcx| tcx.get_diagnostic_item(sym::Hash),
        result: Returns::Hash,
    },
    TraitMethod {
        name: "default",
        path: ("rt::default::Default", "default"),
        for_plain: true,
        implemented: "default",
        find: |tcx| tcx.get_diagnostic_item(sym::Default),
        result: Returns::Same,
    },
    TraitMethod {
        name: "from_str",
        path: ("rt::str::FromStr", "from_str"),
        for_plain: true,
        implemented: "from_str",
        find: |tcx| {
            // The compiler has no name of its own for this one.
            let mut of_core = tcx.traits(tcx.lang_items().copy_trait()?.krate).iter();
            of_core.find(|t| tcx.item_name(**t).as_str() == "FromStr").copied()
        },
        result: Returns::Same,
    },
];

impl TraitMethod {
    /// The method in the `impl` for the type `t`, or why Blood cannot have it, if there is an `impl` at all.
    pub fn find<'tcx>(&self, tcx: TyCtxt<'tcx>, t: &ExposedType) -> Option<Result<Method<'tcx>, String>> {
        let wanted = (self.find)(tcx)?;
        let method = |of| {
            let mut all = tcx.associated_items(of).in_definition_order();
            all.find(|m| m.name().as_str() == self.implemented).map(|m| m.def_id)
        };
        if t.alias.is_some() {
            return tcx.non_blanket_impls_for_ty(wanted, t.ty(tcx)).find_map(|of| {
                let method = method(of).filter(|_| tcx.impl_polarity(of) == ImplPolarity::Positive)?;
                Some(generic::arguments(tcx, t, method)?.map(|args| (method, args)))
            });
        }
        let (item, ty) = (t.item, t.ty(tcx));
        let erased = |ty| tcx.erase_and_anonymize_regions(ty);
        let implemented = tcx.non_blanket_impls_for_ty(wanted, ty).find(|i| {
            let of = tcx.impl_trait_ref(*i).instantiate_identity();
            // `PartialEq` can also be for another type.
            let with_itself = of.args.types().all(|ty| erased(ty) == erased(of.self_ty()));
            let for_item = of.self_ty().ty_adt_def().is_some_and(|adt| adt.did() == item);
            for_item && with_itself && tcx.impl_polarity(*i) == ImplPolarity::Positive
        })?;
        // `impl T<'static>` and `impl<'a> T<'a, 'a>` hold for some values only.
        let of = tcx.impl_trait_ref(implemented).instantiate_identity();
        let mut seen = HashSet::new();
        let ty::Adt(_, args) = of.self_ty().kind() else { return None };
        let holds_for_all = args.regions().all(|r| matches!(r.kind(), ty::ReEarlyParam(_)) && seen.insert(r))
            && tcx.predicates_of(implemented).predicates.is_empty();
        if !holds_for_all {
            return Some(Err(FOR_SOME.into()));
        }
        method(implemented).map(|m| Ok((m, ty::GenericArgs::identity_for_item(tcx, m))))
    }

    /// What the wrapper calls for the type at `path`.
    pub fn call(&self, path: &str) -> String {
        match self.path {
            ("", function) => function.into(),
            (of, function) => format!("<{path} as {of}>::{function}"),
        }
    }

    /// The signature of the wrapper's call, from the one of the method in the `impl`.
    pub fn signature<'tcx>(&self, tcx: TyCtxt<'tcx>, implemented: FnSig<'tcx>) -> FnSig<'tcx> {
        let returns = match self.result {
            Returns::Same => return implemented,
            Returns::Text => {
                let string = tcx.require_lang_item(LangItem::String, DUMMY_SP);
                tcx.type_of(string).instantiate_identity()
            }
            Returns::Hash => tcx.types.u64,
        };
        let first = implemented.inputs()[0];
        tcx.mk_fn_sig([first], returns, false, implemented.safety, implemented.abi)
    }
}

/// `signature` of `item` with every `Self::Item` replaced by the type it stands for, lifetimes included.
pub fn normalized<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, signature: FnSig<'tcx>) -> FnSig<'tcx> {
    let is_alias =
        |ty: Ty<'tcx>| ty.walk().any(|p| p.as_type().is_some_and(|t| matches!(t.kind(), ty::Alias(..))));
    if !signature.inputs_and_output.iter().any(is_alias) {
        return signature;
    }
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::non_body_analysis(tcx, item));
    let ocx = ObligationCtxt::new(&infcx);
    let found = ocx.normalize(&ObligationCause::dummy(), env, signature);
    let holds = ocx.evaluate_obligations_error_on_ambiguity().is_empty()
        && infcx.resolve_regions(CRATE_DEF_ID, env, []).is_empty();
    // What stays an alias is refused where the types are looked at.
    if holds { infcx.fully_resolve(found).unwrap_or(signature) } else { signature }
}
