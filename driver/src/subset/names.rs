//! What the wrapper calls a function by, and what the function is called in Blood.

use super::function::Asked;
use super::{Collector, spelled};
use crate::erased;
use crate::marks::ExposedType;
use crate::subset::instances::Of;
use rustc_hir::def_id::DefId;
use rustc_middle::ty;

pub struct Names {
    /// The path that the wrapper calls.
    pub path: String,
    /// The part of the symbol that is the function's own.
    pub symbol: String,
    /// `Type::method`, or the name alone.
    pub blood: String,
}

impl<'tcx> Collector<'_, 'tcx> {
    pub fn names(&self, asked: &Asked<'_, 'tcx>) -> Result<Names, String> {
        let (item, bare_name) = (asked.item, asked.name());
        let (path, symbol, blood) = match asked.owner {
            Some(owner) => (
                self.method_path(asked, owner),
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
        let path = if asked.of_trait().is_none() {
            path + &erased::named_in_call(self.tcx, item, asked.args, |ty| self.path_of(ty))
        } else {
            path
        };
        Ok(Names { path, symbol, blood })
    }

    /// The path of a method of `owner`, without the types for its own parameters.
    fn method_path(&self, asked: &Asked<'_, 'tcx>, owner: &ExposedType) -> String {
        let tcx = self.tcx;
        let ident = tcx.opt_item_ident(asked.item).expect("a function has a name");
        let Of { by, is_behind } = asked.self_is();
        let behind = |path: &str| match is_behind {
            true => format!("<{path} as rt::ops::Deref>::Target"),
            false => path.to_string(),
        };
        let object = self.objects.get(&self.erased(owner.ty(tcx))).map(|object| &object.path);
        let path = || object.unwrap_or(&self.paths[&owner.named()]);
        match (asked.of_trait(), tcx.trait_of_assoc(asked.item)) {
            (Some(m), _) => m.call(path()),
            (None, Some(of)) => {
                let more = self.trait_arguments(asked, of);
                format!("<{by}{} as {}{more}>::{ident}", behind(path()), self.paths[&of])
            }
            _ if !owner.elements.is_empty() || is_behind => {
                format!("<{}>::{ident}", behind(object.expect("it is one")))
            }
            _ => format!("{}::{ident}", self.paths[&owner.named()]),
        }
    }

    /// What stands for the parameters of the trait `of` that the method is from.
    fn trait_arguments(&self, asked: &Asked<'_, 'tcx>, of: DefId) -> String {
        let tcx = self.tcx;
        // `Self`, and the lifetimes, have no place there.
        let is_named =
            |p: &&ty::GenericParamDef| p.index > 0 && !matches!(p.kind, ty::GenericParamDefKind::Lifetime);
        // The arguments say which `impl` it is, or else the type of the result does.
        let inputs = tcx.fn_sig(asked.item).instantiate_identity().skip_binder().inputs();
        let of_arguments = |p: &ty::GenericParamDef| {
            let mut parts = inputs.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
            parts.any(|ty| ty.is_param(p.index))
        };
        let named = tcx.generics_of(of).own_params.iter().filter(is_named);
        let named =
            named.map(|p| match asked.args[p.index as usize].as_type().filter(|_| !of_arguments(p)) {
                Some(ty) => spelled(tcx, ty).unwrap_or("_".into()),
                None => "_".into(),
            });
        let more = named.collect::<Vec<_>>().join(", ");
        if more.is_empty() { more } else { format!("<{more}>") }
    }
}
