//! Type parameters that stand for any type of Blood's own. What a function may do with such a value has to be known
//! without the type, and `serde` is that: a parameter with `Serialize`, `Deserialize` or `DeserializeOwned` becomes the
//! type `Blood` of `serde_bridge.rs`, which holds any value together with the description of its type.

use super::Collector;
use super::closures::Bounds;
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{Clause, ClauseKind, GenericParamDefKind, Ty, TyKind};
use std::path::PathBuf;

/// One type parameter of a function.
pub struct Value {
    pub name: String,
    /// Where it stands among all parameters of the function.
    index: u32,
    /// What Rust does with it: `Serialize`, and `Deserialize`.
    pub write: bool,
    pub read: bool,
    /// The function may keep the value for longer than the call.
    kept: bool,
    /// `false` for an `impl Serialize`, which no caller can name.
    pub is_named: bool,
}

impl Value {
    /// Whether it needs a copy of what Blood lends for the call.
    pub fn is_owned(&self) -> bool {
        self.kept || self.read
    }
}

const GENERIC: &str = "generic: expose a free function that picks the types";

impl<'tcx> Collector<'_, 'tcx> {
    /// Whether a type parameter of the function has a trait of serde. One without is a value that Rust can only keep and
    /// pass on: see [`crate::erased`].
    pub fn asks_serde(&self, item: DefId) -> bool {
        let tcx = self.tcx;
        let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
        bounds.iter().any(|bound| match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => {
                let krate = tcx.crate_name(of.def_id().krate);
                matches!(of.self_ty().kind(), TyKind::Param(_))
                    && matches!(krate.as_str(), "serde" | "serde_core")
            }
            _ => false,
        })
    }

    /// The type parameters of the function that stand for no closure, or why Blood cannot fill one.
    pub fn values(&mut self, item: DefId, closures: &Bounds<'tcx>) -> Result<Vec<Value>, String> {
        let tcx = self.tcx;
        let generics = tcx.generics_of(item);
        let mut values = Vec::new();
        for parameter in (0..generics.count()).map(|i| generics.param_at(i, tcx)) {
            match parameter.kind {
                GenericParamDefKind::Lifetime => {}
                GenericParamDefKind::Type { .. } if closures.has(parameter.index) => {}
                GenericParamDefKind::Type { synthetic, .. } => values.push(Value {
                    name: parameter.name.to_string(),
                    index: parameter.index,
                    write: false,
                    read: false,
                    kept: false,
                    is_named: !synthetic,
                }),
                GenericParamDefKind::Const { .. } => return Err(GENERIC.into()),
            }
        }
        let mut missing = None;
        for bound in tcx.predicates_of(item).instantiate_identity(tcx).predicates {
            match bound.kind().skip_binder() {
                ClauseKind::Trait(of) => {
                    let Some(value) = values.iter_mut().find(|v| of.self_ty().is_param(v.index)) else {
                        continue;
                    };
                    let name = tcx.item_name(of.def_id());
                    let krate = of.def_id().krate;
                    let is_serde = matches!(tcx.crate_name(krate).as_str(), "serde" | "serde_core");
                    match name.as_str() {
                        "Serialize" if is_serde => value.write = true,
                        "Deserialize" | "DeserializeOwned" if is_serde => value.read = true,
                        // Any value that is only data has these.
                        "Clone" | "Send" | "Sync" | "Unpin" | "Debug" | "UnwindSafe" | "RefUnwindSafe"
                            if tcx.crate_name(krate).as_str() == "core" => {}
                        _ if [LangItem::Sized, LangItem::MetaSized, LangItem::PointeeSized]
                            .iter()
                            .any(|sized| tcx.is_lang_item(of.def_id(), *sized)) => {}
                        _ => missing = missing.or(Some((value.index, name))),
                    }
                    if is_serde && self.serde.is_none() {
                        let source = tcx.used_crate_source(krate);
                        self.serde = source.rlib.clone().or_else(|| source.rmeta.clone());
                    }
                }
                ClauseKind::TypeOutlives(bound) => {
                    let value = values.iter_mut().find(|v| bound.0.is_param(v.index));
                    if let Some(value) = value {
                        value.kept = true;
                    }
                }
                _ => {}
            }
        }
        if let Some(Value { name, .. }) = values.iter().find(|v| !v.write && !v.read) {
            return Err(format!(
                "its type parameter `{name}` has neither `Serialize` nor `Deserialize`, but another one has: give it one \
                 of them too, or expose two functions"
            ));
        }
        if let Some((index, bound)) = missing {
            let name = &values.iter().find(|v| v.index == index).expect("it is from there").name;
            return Err(format!(
                "its type parameter `{name}` needs `{bound}`, and a Blood value has only what serde needs: expose a \
                 function without that bound"
            ));
        }
        if values.len() > MOST {
            return Err(format!("it has more than {MOST} type parameters"));
        }
        Ok(values)
    }

    /// The place among the values of the function that is being described, if the type is one.
    pub fn value(&self, ty: Ty<'tcx>) -> Option<usize> {
        self.values.iter().position(|v| ty.is_param(v.index))
    }

    /// Whether the bound is about a value. A `Deserialize<'a>` lets the value borrow, but this one never does.
    pub fn is_of_value(&self, bound: Clause<'tcx>) -> bool {
        let ty = match bound.kind().skip_binder() {
            ClauseKind::Trait(of) => of.self_ty(),
            ClauseKind::TypeOutlives(of) => of.0,
            _ => return false,
        };
        self.value(ty).is_some()
    }
}

/// The size of `EXPECTED` in `serde_bridge.rs`.
const MOST: usize = 8;

/// Where the crate is whose traits the bounds are. The wrappers use it by that, so the crate itself does not have to
/// depend on it.
pub type Serde = Option<PathBuf>;
