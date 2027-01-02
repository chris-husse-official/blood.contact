//! What the wrappers call a type or a function.

use super::Collector;
use crate::erased;
use crate::given::Writer;
use crate::marks::ExposedType;
use rustc_hir::LangItem;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Symbol, kw};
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
                    | DefKind::Union
                    | DefKind::TyAlias
                    | DefKind::Trait
                    | DefKind::Fn
                    | DefKind::Const
                    | DefKind::Static { .. }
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

/// The name of `item` after the one of its module, if that says something: many a module is called `error`.
pub fn with_module(tcx: TyCtxt<'_>, item: DefId) -> Option<String> {
    let modules = std::iter::successors(tcx.opt_parent(item), |of| tcx.opt_parent(*of));
    let module = modules
        .filter_map(|of| tcx.opt_item_name(of))
        .find(|name| !matches!(name.as_str(), "error" | "errors" | "err"))?;
    let words = module.as_str().split('_').filter(|word| !word.is_empty());
    let capital = |word: &str| {
        let mut rest = word.chars();
        rest.next().into_iter().flat_map(char::to_uppercase).chain(rest).collect::<String>()
    };
    Some(words.map(capital).collect::<String>() + tcx.item_name(item).as_str())
}

/// The name without the crate and the modules that an import puts in front of it.
pub fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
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

impl<'tcx> Collector<'_, 'tcx> {
    /// The type, or the first of its arguments, that the wrappers cannot name: one of a crate that only another one knows.
    pub fn nameless(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let ty::Adt(..) = ty.kind() else { return None };
        if self.exposed_as(ty).is_some() {
            return None;
        }
        ty.walk().filter_map(|part| part.as_type()).find(|part| {
            let Some(adt) = part.ty_adt_def().filter(|adt| !adt.did().is_local()) else { return false };
            let item = adt.did();
            !self.paths.contains_key(&item)
                && !self.has_global_allocator(*part)
                && name_here(self.tcx, &path_in(self.tcx, item).0).is_none()
        })
    }

    pub fn has_global_allocator(&self, allocator: Ty<'tcx>) -> bool {
        allocator.ty_adt_def().is_some_and(|a| self.tcx.is_lang_item(a.did(), LangItem::GlobalAlloc))
    }

    /// The type as the wrappers write it.
    pub fn source(&self, ty: Ty<'tcx>) -> String {
        if let Some(p) = erased::parameter(self.tcx, ty) {
            return erased::path(p);
        }
        // With the type parameters of the function that it stands in.
        if let Some(object) = self.object(ty) {
            return object.path;
        }
        match *ty.kind() {
            ty::Tuple(parts) => {
                format!("({})", parts.iter().map(|part| self.source(part) + ",").collect::<String>())
            }
            ty::Array(of, len) => {
                format!("[{}; {}]", self.source(of), self.array_len(len).unwrap_or(0))
            }
            ty::Adt(adt, args) => {
                if let Some(ExposedType { alias: Some(alias), .. }) = self.exposed_as(ty)
                    && let Some(path) = self.paths.get(alias)
                {
                    return path.clone();
                }
                let path = match self.paths.get(&adt.did()) {
                    Some(path) => path.clone(),
                    None => path_of(self.tcx, adt.did()),
                };
                let args = args.iter().filter_map(|arg| match arg.kind() {
                    ty::GenericArgKind::Lifetime(_) => Some("'static".to_string()),
                    // The wrappers have no name for the global allocator, and need none.
                    ty::GenericArgKind::Type(ty) if self.has_global_allocator(ty) => None,
                    ty::GenericArgKind::Type(ty) => Some(self.source(ty)),
                    ty::GenericArgKind::Const(value) => Some(value.to_string()),
                });
                let args: Vec<_> = args.collect();
                if args.is_empty() { path } else { format!("{path}<{}>", args.join(", ")) }
            }
            // No wrapper is a place to check a lifetime: Blood does that.
            ty::Ref(_, to, mutability) => {
                format!("&'static {}{}", if mutability.is_mut() { "mut " } else { "" }, self.source(to))
            }
            ty::Slice(of) => format!("[{}]", self.source(of)),
            ty::Dynamic(..) => {
                // By its path, which a trait has here as in the module of the driver's own types.
                let of = ty::fold_regions(self.tcx, ty, |_, _| self.tcx.lifetimes.re_static);
                let names: Vec<_> = (0..self.scope.len()).map(|p| Symbol::intern(&erased::path(p))).collect();
                Writer::new(self, Vec::new(), &names).source(of).map_or(ty.to_string(), |of| format!("({of})"))
            }
            _ => ty.to_string(),
        }
    }
}
