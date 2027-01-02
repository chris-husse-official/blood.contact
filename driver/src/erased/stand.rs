//! The Rust types that stand for Blood's: which one, for what size, and how the wrappers write it.

use super::Parameter;
use crate::kinds::{apart, exact::make as exact};
use rustc_hir::LangItem;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_middle::ty::elaborate::elaborate;
use rustc_middle::ty::{self, ClauseKind, GenericArg, GenericArgs, GenericArgsRef, Ty, TyCtxt};
use rustc_span::Symbol;
use std::sync::Mutex;

pub(super) const MODULE: &str = "__blood_any";

/// The two types that stand for Blood's: any one, and one that is `Copy`.
/// The module with the wrappers.
pub(super) const WRAPPERS: &str = "__blood_wrappers";

pub(super) const STANDS: [&str; 2] = ["Any", "Bits"];

fn stand(tcx: TyCtxt<'_>, is_copy: bool) -> DefId {
    added(tcx, STANDS[is_copy as usize])
}

/// What has this name in the module that the driver adds.
fn added(tcx: TyCtxt<'_>, name: &str) -> DefId {
    let name = Symbol::intern(name);
    let item = tcx.module_children_local(module(tcx).expect_local()).iter().find(|c| c.ident.name == name);
    item.expect("an item of the module").res.def_id()
}

/// The module that the driver adds. A crate can have thousands of items beside it, and every type with a value of Blood asks for it,
/// so it is looked for once.
pub fn module(tcx: TyCtxt<'_>) -> DefId {
    let mut known = KNOWN.lock().expect("nothing panics with it");
    *known.get_or_insert_with(|| {
        let module = tcx.module_children_local(CRATE_DEF_ID).iter().find(|c| c.ident.as_str() == MODULE);
        module.expect("a part of the crate").res.def_id()
    })
}

/// That of the run. The number of an item holds for one.
static KNOWN: Mutex<Option<DefId>> = Mutex::new(None);

/// Another run begins, with a module of its own.
pub fn forget_module() {
    *KNOWN.lock().expect("nothing panics with it") = None;
}

/// Whether the item is that module.
pub fn is_module(tcx: TyCtxt<'_>, item: DefId) -> bool {
    item.is_local() && tcx.def_kind(item) == DefKind::Mod && tcx.opt_item_name(item).is_some_and(|name| name.as_str() == MODULE)
}

/// The function in [`super::SOURCE`] that stands where `Any::type_id` would.
pub fn unknown_type(tcx: TyCtxt<'_>) -> DefId {
    added(tcx, "unknown_type")
}

const ASKED: &str = "Asked";

/// The type for a value that is only like a key, whatever its size.
pub fn asked(tcx: TyCtxt<'_>) -> Ty<'_> {
    tcx.type_of(added(tcx, ASKED)).instantiate_identity()
}

/// Whether it is the type of [`asked`].
pub fn is_asked<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let ty::Adt(adt, _) = ty.kind() else { return false };
    is_added(tcx, adt.did()) && tcx.item_name(adt.did()).as_str() == ASKED
}

/// How the wrappers write it.
pub fn path_of_asked() -> String {
    format!("crate::{MODULE}::{ASKED}")
}

/// The type for the parameter number `p`, for values of `size` words, or of the type with this size.
pub fn stand_in(tcx: TyCtxt<'_>, size: usize, p: usize, is_copy: bool) -> Ty<'_> {
    if let Some(number) = exact::ty(tcx, size) {
        return number;
    }
    let number = |n: usize| GenericArg::from(ty::Const::from_target_usize(tcx, n as u64));
    Ty::new_adt(tcx, tcx.adt_def(stand(tcx, is_copy)), tcx.mk_args(&[number(size), number(p)]))
}

/// Whether the item is one of the two types, or something else of their module: `Asked`.
pub(super) fn is_stand(tcx: TyCtxt<'_>, item: DefId) -> bool {
    item.is_local()
        && tcx.opt_parent(item).and_then(|module| tcx.opt_item_name(module)).is_some_and(|name| name.as_str() == MODULE)
}

/// The number of the parameter that the type stands for, if it does, and whether its values are `Copy`.
pub(super) fn stands_for<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<(usize, bool)> {
    let ty::Adt(adt, args) = ty.kind() else { return None };
    let is_ours = adt.did().is_local()
        && tcx.opt_item_name(tcx.parent(adt.did())).is_some_and(|name| name.as_str() == MODULE);
    let name = is_ours.then(|| tcx.item_name(adt.did()))?;
    let which = STANDS.iter().position(|stand| name.as_str() == *stand)?;
    Some((args.const_at(1).try_to_target_usize(tcx).expect("a number") as usize, which == 1))
}

/// The number of the parameter that the type stands for, if it does.
pub fn parameter<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<usize> {
    stands_for(tcx, ty).map(|(p, _)| p)
}

/// Whether the type stands for one type of Blood alone, whatever asks for it: see [`crate::kinds::apart`]. One that is `Copy` does
/// not: the same type of Blood is another one in Rust where no `Copy` is asked for.
pub fn is_told_apart<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    stands_for(tcx, ty).is_some_and(|(p, is_copy)| p >= apart::FIRST && !is_copy)
}

/// Whether the type is the one for values that are `Copy`.
pub fn is_bits<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    stands_for(tcx, ty).is_some_and(|(_, is_copy)| is_copy)
}

/// Whether the type is one that stands for Blood's, on any of the two ways: `Any` and `Bits` here, `Blood` of
/// `kinds/serde/bridge`.
pub fn is_value<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let ty::Adt(adt, _) = ty.kind() else { return false };
    let item = adt.did();
    let names = [("Any", MODULE), ("Bits", MODULE), ("Blood", "serde_bridge")];
    is_added(tcx, item)
        && names.contains(&(tcx.item_name(item).as_str(), tcx.item_name(tcx.parent(item)).as_str()))
}

/// Whether the item is in one of the modules that the driver has added.
pub fn is_added(tcx: TyCtxt<'_>, item: DefId) -> bool {
    let Some(item) = item.as_local() else { return false };
    let mut module = tcx.parent_module_from_def_id(item);
    while !module.is_top_level_module() {
        let above = tcx.parent_module_from_def_id(module.to_local_def_id());
        if above.is_top_level_module() {
            return [MODULE, WRAPPERS].contains(&tcx.item_name(module.to_def_id()).as_str());
        }
        module = above;
    }
    false
}

/// Whether `item` asks that its type parameter with this index is `Copy`, by itself or by a trait that says so.
pub fn is_copy(tcx: TyCtxt<'_>, item: DefId, index: u32) -> bool {
    let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
    elaborate(tcx, bounds).any(|bound| match bound.kind().skip_binder() {
        ClauseKind::Trait(of) => {
            of.self_ty().is_param(index) && tcx.is_lang_item(of.def_id(), LangItem::Copy)
        }
        _ => false,
    })
}

/// How the wrappers write the type where it can have any size, and be `Copy` or not: `wrappers::sized_function` knows this
/// text.
pub fn path(p: usize) -> String {
    format!("crate::{MODULE}::Any<N{p}, {p}>")
}

/// Every choice of one of each.
pub fn choices(of: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut all = vec![Vec::new()];
    for each in of {
        all = all.iter().flat_map(|some| each.iter().map(|n| [&some[..], &[*n]].concat())).collect();
    }
    all
}

/// How the wrappers write the type for a value of this size.
pub fn path_of_size(size: usize, p: usize, element: &Parameter) -> String {
    match exact::name(size) {
        Some(name) => name.into(),
        None => format!("crate::{MODULE}::{}<{size}, {p}>", STANDS[element.needs.contains("copy") as usize]),
    }
}

/// The same inside of a wrapper, where the size is a parameter of the function: `N0` for the first type.
pub fn path_of_any_size(p: usize, element: &Parameter) -> String {
    format!("crate::{MODULE}::{}<N{p}, {p}>", STANDS[element.needs.contains("copy") as usize])
}

/// The same where the number of the parameter is one of an `impl`, too: `P0` for the first type.
pub fn path_of_number(p: usize, is_bits: bool) -> String {
    format!("crate::{MODULE}::{}<N{p}, P{p}>", STANDS[is_bits as usize])
}

/// The arguments of `item` with a stand-in for each type, of `size` words, and `lifetime` for each lifetime.
pub fn arguments<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    size: impl Fn(usize) -> usize,
    mut lifetime: impl FnMut(&ty::GenericParamDef) -> GenericArg<'tcx>,
) -> GenericArgsRef<'tcx> {
    let mut types = 0;
    GenericArgs::for_item(tcx, item, |p, _| match p.kind {
        ty::GenericParamDefKind::Type { .. } => {
            types += 1;
            stand_in(tcx, size(types - 1), types - 1, is_copy(tcx, item, p.index)).into()
        }
        _ => lifetime(p),
    })
}
