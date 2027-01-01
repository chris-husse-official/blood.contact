//! What the wrappers call a type or a function.

use crate::erased;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::kw;
use std::collections::{HashMap, VecDeque};

/// A path for every type and function that code in a child module of the crate root can name.
pub fn paths_from_root(tcx: TyCtxt<'_>) -> HashMap<DefId, String> {
    let mut paths = HashMap::new();
    let mut modules = VecDeque::from([(CRATE_DEF_ID, "crate".to_string())]);
    while let Some((module, module_path)) = modules.pop_front() {
        for child in tcx.module_children_local(module) {
            let Res::Def(kind, item) = child.res else { continue };
            if !matches!(
                kind,
                DefKind::Struct
                    | DefKind::Enum
                    | DefKind::TyAlias
                    | DefKind::Trait
                    | DefKind::Fn
                    | DefKind::Mod
            ) || !child.vis.is_accessible_from(CRATE_DEF_ID, tcx)
                || child.ident.name == kw::Underscore
                || paths.contains_key(&item)
            {
                continue;
            }
            let path = format!("{module_path}::{}", child.ident);
            if let (DefKind::Mod, Some(module)) = (kind, item.as_local()) {
                modules.push_back((module, path.clone()));
            }
            paths.insert(item, path);
        }
    }
    paths
}

/// The type at `path` as the wrappers write it, with these numbers of parameters.
pub fn object_path(path: &str, lifetimes: usize, of: &[usize]) -> String {
    let arguments: Vec<_> = vec!["'static".to_string(); lifetimes]
        .into_iter()
        .chain(of.iter().map(|p| erased::path(*p)))
        .collect();
    if arguments.is_empty() { path.into() } else { format!("{path}<{}>", arguments.join(", ")) }
}

/// How the wrappers write a type without a path: a number, a text, a value of Blood, or several of them.
pub fn spelled<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<String> {
    if let Some(number) = erased::parameter(tcx, ty) {
        return Some(erased::path(number));
    }
    match *ty.kind() {
        ty::Slice(of) => Some(format!("[{}]", spelled(tcx, of)?)),
        ty::Str => Some("str".into()),
        _ if ty.is_primitive() => Some(ty.to_string()),
        _ => None,
    }
}

/// The path of a type of another crate.
pub fn path_of(tcx: TyCtxt<'_>, item: DefId) -> String {
    let (krate, rest) = path_in(tcx, item);
    format!("::{}::{rest}", name_here(tcx, &krate).unwrap_or(krate))
}

/// The crate through which the item can be reached, and its path there.
pub fn path_in(tcx: TyCtxt<'_>, item: DefId) -> (String, String) {
    let path = with_no_trimmed_paths!(tcx.def_path_str(item));
    let (krate, rest) = path.split_once("::").expect("a type of another crate");
    (krate.into(), rest.into())
}

/// What the crate that is compiled calls the crate `name`, if it depends on that one itself. Only then can the wrappers
/// name it.
pub fn name_here(tcx: TyCtxt<'_>, name: &str) -> Option<String> {
    if ["std", "core", "alloc"].contains(&name) {
        return Some(name.into());
    }
    // The name of a library's file has a number that no other one has. There can be two versions of one crate.
    let stem = |path: &std::path::Path| path.file_stem().map(ToOwned::to_owned);
    let named = tcx.crates(()).iter().filter(|krate| tcx.crate_name(**krate).as_str() == name);
    let files: Vec<_> =
        named.flat_map(|krate| tcx.used_crate_source(*krate).paths().filter_map(|p| stem(p))).collect();
    let is_it = |path: &std::path::Path| stem(path).is_some_and(|stem| files.contains(&stem));
    let mut externs = tcx.sess.opts.externs.iter();
    let found =
        externs.find(|(_, entry)| entry.files().into_iter().flatten().any(|file| is_it(file.original())));
    found.map(|(name, _)| name.clone())
}
