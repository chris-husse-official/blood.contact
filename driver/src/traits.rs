//! The methods that a type gets from the traits of the standard library.
//!
//! One rule for all of them: they follow from the `impl`. Whatever exposes the type exposes them with it, and a list
//! of methods names them like the type's own. One that cannot cross, or whose name a method of the type has already,
//! is recorded as skipped.

use crate::generic::{self, FOR_SOME};
use crate::kinds::parts::take as parts;
pub use crate::kinds::parts::take::VARIANT;
use crate::marks::ExposedType;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, FnSig, GenericArgsRef, ImplPolarity, Ty, TyCtxt};
use rustc_span::{DUMMY_SP, sym};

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
    /// The method that is looked for in the `impl`: the trait's one without a body, which every `impl` writes, or one that it may
    /// have.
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
    /// A list of texts.
    Texts,
}

/// The texts of what caused an error, and of what caused that.
const CAUSES: &str = "causes";

pub const METHODS: [TraitMethod; 12] = [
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
    TraitMethod {
        name: "to_debug",
        path: ("", "debug_of"),
        for_plain: true,
        implemented: "fmt",
        find: |tcx| tcx.get_diagnostic_item(sym::Debug),
        result: Returns::Text,
    },
    // `Error` asks for no method of its own, so this goes by the `fmt` that every error has.
    TraitMethod {
        name: CAUSES,
        path: ("", "causes_of"),
        for_plain: true,
        implemented: "fmt",
        find: |tcx| tcx.get_diagnostic_item(sym::Display),
        result: Returns::Texts,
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
    // Only where the `impl` has one of its own: any other is `duplicate` with another name.
    TraitMethod {
        name: "clone_from",
        path: ("rt::clone::Clone", "clone_from"),
        for_plain: false,
        implemented: "clone_from",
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
    // No trait has it, and this one is there for each type: `From<T> for T` gives the value back, and what crosses is the
    // variant that it is.
    TraitMethod {
        name: VARIANT,
        path: ("rt::convert::From<_>", "from"),
        for_plain: false,
        implemented: "from",
        find: |tcx| tcx.get_diagnostic_item(sym::From),
        result: Returns::Same,
    },
];

/// Whether it is an error, for every lifetime. One with values of Blood in it says nothing of its causes: their texts could be
/// those of values, which need not have one.
fn has_causes<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType) -> bool {
    let is_error = |of| generic::implements(tcx, generic::env_of(tcx, t), of, t.ty(tcx));
    t.elements.is_empty() && tcx.get_diagnostic_item(sym::Error).is_some_and(is_error)
}

/// The methods of [`METHODS`] as their traits have them, each with its name in Blood.
pub fn known(tcx: TyCtxt<'_>) -> Vec<(DefId, &'static str)> {
    let methods = METHODS.iter().filter(|m| m.name != VARIANT).filter_map(|m| {
        let mut all = tcx.associated_items((m.find)(tcx)?).in_definition_order();
        Some((all.find(|item| item.name().as_str() == m.implemented)?.def_id, m.name))
    });
    methods.collect()
}

/// The traits of [`METHODS`] that `t` has with other parameters only, or only a borrow of it, each with the name of its method
/// in Blood and whether it is the borrow. Not those that an import offers like any other trait, for which [`crate::import`]
/// finds that out, and not those whose method only follows from another one: `clone_from` from `duplicate`.
pub fn only_in_table<'tcx>(tcx: TyCtxt<'tcx>, t: &ExposedType) -> impl Iterator<Item = (DefId, &'static str, bool)> {
    METHODS.iter().filter(|m| ![VARIANT, "next", "eq", "clone_from", CAUSES].contains(&m.name)).filter_map(move |m| {
        let of = (m.find)(tcx)?;
        let is_it = |ty: ty::Ty<'_>| ty.ty_adt_def().is_some_and(|adt| adt.did() == t.item);
        let all = tcx.all_impls(of).filter(|one| tcx.impl_polarity(*one) == ImplPolarity::Positive);
        let all = all.map(|one| tcx.impl_trait_ref(one).instantiate_identity().self_ty());
        let all: Vec<_> = all.filter(|ty| is_it(ty.peel_refs())).collect();
        (!all.is_empty() && m.find(tcx, t).is_none()).then(|| (of, m.name, !all.into_iter().any(is_it)))
    })
}

impl TraitMethod {
    /// The method in the `impl` for the type `t`, or why Blood cannot have it, if there is an `impl` at all.
    pub fn find<'tcx>(&self, tcx: TyCtxt<'tcx>, t: &ExposedType) -> Option<Result<Method<'tcx>, String>> {
        let wanted = (self.find)(tcx)?;
        if self.name == VARIANT {
            return parts::find(tcx, wanted, t);
        }
        if self.name == CAUSES && !has_causes(tcx, t) {
            return None;
        }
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
        if !generic::implements(tcx, generic::env_of(tcx, t), wanted, ty) {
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
            Returns::Texts => {
                let string = tcx.require_lang_item(LangItem::String, DUMMY_SP);
                let text = tcx.type_of(string).instantiate_identity();
                Ty::new_diagnostic_item(tcx, text, sym::Vec).expect("a type of the standard library")
            }
        };
        let first = implemented.inputs()[0];
        tcx.mk_fn_sig([first], returns, false, implemented.safety, implemented.abi)
    }
}
