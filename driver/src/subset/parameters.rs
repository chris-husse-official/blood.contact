//! The parameters of a function: what each is called, and how it crosses.

use super::function::Asked;
use super::{Collector, Refusal, Shape};
use crate::kinds::closure::bounds::Bounds;
use crate::reasons;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{FnSig, GenericArgsRef, TyCtxt};

/// The name of each parameter.
pub fn names(tcx: TyCtxt<'_>, asked: &Asked<'_, '_>) -> Vec<String> {
    let names = tcx.fn_arg_idents(asked.item).iter().enumerate();
    let names = names.map(|(i, ident)| ident.map_or(format!("arg{i}"), |ident| ident.name.to_string()));
    let mut names: Vec<String> = names.collect();
    if asked.takes_apart() {
        names[0] = "self".into();
    }
    // `self` is a value of the exposed type, and this is another one.
    if asked.self_is().other.is_some() && names.first().is_some_and(|name| name == "self") {
        names[0] = "of".into();
    }
    names
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Each parameter with its name in `names`: a closure of Blood's, or a value.
    pub fn parameters(
        &self,
        (item, args): (DefId, GenericArgsRef<'tcx>),
        signature: FnSig<'tcx>,
        names: Vec<String>,
        closures: &Bounds<'tcx>,
    ) -> Result<Vec<(String, Shape)>, String> {
        let mut parameters = Vec::new();
        for (ty, name) in signature.inputs().iter().zip(names) {
            let refused = |Refusal { ty, why }: Refusal<'tcx>| reasons::parameter(&name, ty, &why);
            let shape = match self.closure(closures, item, *ty) {
                Some(Err(why)) if why.ty != *ty => {
                    let Refusal { ty, why } = why;
                    return Err(format!("the closure `{name}` has `{ty}` in its type, which {why}"));
                }
                Some(closure) => Shape::Closure(Box::new(closure.map_err(refused)?)),
                None => match self.like_parameter(item, args, *ty) {
                    Some(like) => like.map_err(refused)?,
                    None => match self.parameter(*ty) {
                        Ok(shape) => shape,
                        Err(why) => self.lent_parameter_of_parts(*ty).ok_or_else(|| refused(self.about_value(why)))?,
                    },
                },
            };
            parameters.push((name, shape));
        }
        Ok(parameters)
    }
}
