//! What the wrapper calls a function by, and what the function is called in Blood.

use super::function::Asked;
use super::{Collector, constant, object_path};
use crate::erased;
use crate::marks::ExposedType;
use crate::subset::instances::Of;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty};
use rustc_span::sym;
use std::borrow::Cow;

/// The name with letters that Blood and the linker take: each other one is its number in Unicode, so `größe` is `gr_f6_df_e`.
pub fn in_ascii(name: &str) -> Cow<'_, str> {
    if name.is_ascii() {
        return name.into();
    }
    let (mut all, mut is_number) = (String::new(), false);
    for c in name.chars() {
        let is_start = all.is_empty() || all.ends_with('.') || all.ends_with("__");
        if (is_number || !c.is_ascii()) && !is_start && c != '_' && c != '.' && !all.ends_with('_') {
            all.push('_');
        }
        match c.is_ascii() {
            true => all.push(c),
            // No name starts with a digit.
            false => all += &format!("{}{:x}", if is_start { "u" } else { "" }, c as u32),
        }
        is_number = !c.is_ascii();
    }
    all.into()
}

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
        let Of { by, behind: levels, other } = asked.self_is();
        let behind = |path: &str| {
            (0..levels).fold(path.to_string(), |path, _| format!("<{path} as rt::ops::Deref>::Target"))
        };
        // Of data with type parameters the path says these, too, as that of an object does.
        let filled = || {
            let of: Vec<_> = (0..owner.elements.len()).collect();
            (!of.is_empty()).then(|| object_path(&self.paths[&owner.named()], 0, &of))
        };
        let object = self.objects.get(&self.erased(owner.ty(tcx))).map(|object| object.path.clone()).or_else(filled);
        let object = object.as_ref();
        let path = || object.unwrap_or(&self.paths[&owner.named()]);
        match (asked.of_trait(), tcx.trait_of_assoc(asked.item)) {
            (Some(m), _) => m.call(path()),
            (None, Some(of)) if other.is_some() => {
                let more = self.trait_arguments(asked, of);
                let other = other.expect("it has been looked at");
                format!("<{other} as {}{more}>::{ident}", self.paths[&of])
            }
            (None, Some(of)) => {
                let more = self.trait_arguments(asked, of);
                format!("<{by}{} as {}{more}>::{ident}", behind(path()), self.paths[&of])
            }
            _ if !owner.elements.is_empty() || levels > 0 => {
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
        let inputs: &[_] = match constant::is_one(tcx, asked.item) {
            true => &[],
            false => tcx.fn_sig(asked.item).instantiate_identity().skip_binder().inputs(),
        };
        let of_arguments = |p: &ty::GenericParamDef| {
            let mut parts = inputs.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
            parts.any(|ty| ty.is_param(p.index))
        };
        let named = tcx.generics_of(of).own_params.iter().filter(is_named);
        let named =
            named.map(|p| match asked.args[p.index as usize].as_type().filter(|_| !of_arguments(p)) {
                Some(ty) => self.form_of(ty),
                None => "_".into(),
            });
        let more = named.collect::<Vec<_>>().join(", ");
        if more.is_empty() { more } else { format!("<{more}>") }
    }

    /// How the wrappers write a type of which the compiler has to know no more than what it is at the outside: `[_]` is not
    /// `Vec<_>`, and a `Vec` has one trait for both.
    fn form_of(&self, ty: Ty<'tcx>) -> String {
        if let Some(number) = erased::parameter(self.tcx, ty) {
            return erased::path(number);
        }
        if let Some(path) = self.path_of(ty) {
            return path;
        }
        match *ty.kind() {
            ty::Str => "str".into(),
            ty::Slice(of) => format!("[{}]", self.form_of(of)),
            ty::Adt(adt, args) if self.tcx.is_diagnostic_item(sym::Vec, adt.did()) => {
                format!("rt::vec::Vec<{}>", self.form_of(args.type_at(0)))
            }
            ty::Tuple(parts) => format!("({})", parts.iter().map(|part| self.form_of(part) + ",").collect::<String>()),
            _ => "_".into(),
        }
    }
}
