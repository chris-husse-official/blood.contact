//! The type parameters of a function or a container by name: in the view, in a call, and in a message.

use super::bounds::{GIVEN, OWN_IMPL};
use super::stand::{MODULE, STANDS, parameter, path};
use super::{Needs, Parameter, WORDS};
use crate::kinds::{apart, closure::waits, own_trait};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, GenericArgsRef, Ty, TyCtxt};
use rustc_span::{Symbol, sym};
use std::collections::{BTreeMap, BTreeSet};

/// The parameters of which the function takes a value or a `Vec`, and not only a borrow of one.
pub fn taken<'tcx>(tcx: TyCtxt<'tcx>, inputs: &[Ty<'tcx>]) -> BTreeSet<usize> {
    let value = |ty: Ty<'tcx>| match *ty.kind() {
        ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Vec, adt.did()) => args.type_at(0),
        _ => ty,
    };
    inputs.iter().filter_map(|ty| parameter(tcx, value(*ty))).collect()
}

/// The parameters with a number from `count` on that are in the type.
pub fn new_in<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, count: usize) -> BTreeSet<usize> {
    let parts = ty.walk().filter_map(|part| part.as_type());
    parts.filter_map(|ty| parameter(tcx, ty)).filter(|p| *p >= count).collect()
}

/// The names of the type parameters that `item` has itself and for which `args` has new ones, after those in `scope`. No two
/// are the same: of `fn put<U>(..)` of a type with a `U`, Blood's is a `U2`.
pub fn new_parameters<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    args: GenericArgsRef<'tcx>,
    scope: &[Symbol],
) -> Vec<Symbol> {
    let count = scope.len();
    let mut found: BTreeMap<usize, Symbol> = BTreeMap::new();
    for p in &tcx.generics_of(item).own_params {
        let Some(ty) = args[p.index as usize].as_type() else { continue };
        // A mark can have picked a type of the crate that has some in it.
        for part in new_in(tcx, ty, count) {
            let is_itself = parameter(tcx, ty) == Some(part);
            // An `impl Trait` has no name of its own.
            let name = match p.kind {
                ty::GenericParamDefKind::Type { synthetic: false, .. } if is_itself => p.name,
                _ if is_itself => Symbol::intern(&format!("T{}", p.index)),
                _ if waits::is_open(tcx, item, p.index) => sym::Output,
                _ => Symbol::intern(&format!("T{part}")),
            };
            found.entry(part).or_insert(name);
        }
    }
    let mut names: Vec<Symbol> = Vec::new();
    for name in found.values() {
        // A name that a later one has by itself stays free for that.
        let is_taken = |new: Symbol| {
            scope.contains(&new) || names.contains(&new) || new != *name && found.values().any(|own| *own == new)
        };
        let others = (2..).map(|n| Symbol::intern(&format!("{name}{n}")));
        names.push(std::iter::once(*name).chain(others).find(|new| !is_taken(*new)).expect("there is always one more"));
    }
    names
}

/// `K: hash, V: ..` as the parameters of a type or a function.
pub fn named(names: &[Symbol], needs: &Needs) -> Vec<Parameter> {
    let of = |p: usize| {
        let own = needs.iter().filter(|(q, _)| *q == p);
        let mut all: BTreeSet<_> = own.map(|(_, name)| own_trait::need::with_names(name, names)).collect();
        all.remove(OWN_IMPL);
        all.remove(GIVEN);
        all.remove(apart::NEED);
        if all.contains("ord") {
            all.remove("partial_ord");
        }
        all
    };
    names
        .iter()
        .enumerate()
        .map(|(p, name)| Parameter {
            name: name.to_string(),
            needs: of(p),
            is_exact: false,
            is_apart: needs.contains(&(p, apart::NEED)),
            is_never_exact: needs.contains(&(p, OWN_IMPL)),
            is_given: needs.contains(&(p, GIVEN)),
        })
        .collect()
}

/// A type that a mark can name without an item of that name: the numbers, `bool`, `char` and `String`.
pub fn simple<'tcx>(tcx: TyCtxt<'tcx>, name: Symbol) -> Option<Ty<'tcx>> {
    let types = &tcx.types;
    Some(match name.as_str() {
        "u8" => types.u8,
        "u16" => types.u16,
        "u32" => types.u32,
        "u64" => types.u64,
        "usize" => types.usize,
        "i8" => types.i8,
        "i16" => types.i16,
        "i32" => types.i32,
        "i64" => types.i64,
        "isize" => types.isize,
        "f32" => types.f32,
        "f64" => types.f64,
        "bool" => types.bool,
        "char" => types.char,
        "str" => types.str_,
        "String" => tcx.type_of(tcx.lang_items().string()?).instantiate_identity(),
        _ => return None,
    })
}

/// How a call names the parameters that `item` has itself, if it has to: `::<.., _>`. The new ones have a name, and nothing
/// else says which list a result is that could be any.
pub fn named_in_call<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    args: GenericArgsRef<'tcx>,
    picked: impl Fn(Ty<'tcx>) -> Option<String>,
) -> String {
    let own = tcx.generics_of(item).own_params.iter();
    let of = own.filter_map(|p| match p.kind {
        ty::GenericParamDefKind::Type { synthetic: false, .. } => {
            let ty = args[p.index as usize].expect_ty();
            let is_list = matches!(ty.kind(), ty::Adt(adt, _) if tcx.is_diagnostic_item(sym::Vec, adt.did()));
            let signature = tcx.fn_sig(item).instantiate_identity().skip_binder();
            let is_used =
                |ty: &Ty<'tcx>| ty.walk().any(|part| part.as_type().is_some_and(|ty| ty.is_param(p.index)));
            Some(parameter(tcx, ty).map(path).or_else(|| match signature.inputs().iter().any(is_used) {
                true => None,
                false if is_list => Some("rt::vec::Vec<_>".into()),
                false => picked(ty),
            }))
        }
        ty::GenericParamDefKind::Const { .. } => Some(
            args[p.index as usize].expect_const().try_to_target_usize(tcx).map(|number| number.to_string()),
        ),
        _ => None,
    });
    let of: Vec<Option<String>> = of.collect();
    if of.iter().all(Option::is_none) {
        return String::new();
    }
    format!("::<{}>", of.into_iter().map(|path| path.unwrap_or("_".into())).collect::<Vec<_>>().join(", "))
}

/// The message with the names of the type parameters in place of their stand-ins.
pub fn readable(message: String, scope: &[Symbol]) -> String {
    let mut message = message;
    for (p, name) in scope.iter().enumerate() {
        for path in [format!("{MODULE}::"), String::new()] {
            for stand in STANDS {
                message = message.replace(&format!("{path}{stand}<{WORDS}, {p}>"), name.as_str());
            }
        }
    }
    message
}
