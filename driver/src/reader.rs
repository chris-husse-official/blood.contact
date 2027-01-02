//! The public API of the crates of an import, as rustc knows it.
//!
//! What can be reached from a crate's root is there under the shortest path that leads to it. All else that somebody who
//! reads the crate's documentation would look for is left out with a reason. Nothing here decides whether a signature can
//! cross: that is up to [`crate::subset`].
//!
//! Blood gives a generic type its parameters, and for that the type needs a `pub type`. They are in a module that the
//! driver adds to the crate, [`MODULE`], so the crates are read twice: once for the module, and once with it.

use crate::erased;
use crate::import;
use crate::json;
use crate::reasons;
use crate::subset::{self, Skipped};
use crate::traits;
use crate::wrappers::SERDE;
use rustc_hir::LangItem;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, CrateNum, DefId, LOCAL_CRATE};
use rustc_middle::metadata::{ModChild, Reexport};
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, ClauseKind, GenericParamDefKind, Ty, TyCtxt, TypingEnv};
use rustc_span::{FileName, RemapPathScopeComponents, Symbol, sym};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The module with the `pub type`s. Each is called `N` and the number of its item.
pub const MODULE: &str = "__blood_import";

/// What to import.
pub struct Request {
    pub crates: Vec<Wanted>,
}

pub struct Wanted {
    /// As on crates.io.
    pub name: String,
    /// Its name in Blood, and in the crate that is compiled.
    pub by: String,
    /// Only for one that is on this machine.
    pub path: Option<PathBuf>,
    pub require: Vec<String>,
    pub exact: Vec<String>,
}

impl Request {
    /// What `cargo-blood` has written.
    pub fn parse(text: &str) -> Option<Request> {
        let strings = |krate: &str, key: &str| json::member(krate, key).map(json::strings).unwrap_or_default();
        let crates = json::items(json::member(text, "crates")?).into_iter().map(|krate| {
            Some(Wanted {
                name: json::string_member(krate, "name")?,
                by: json::string_member(krate, "as")?,
                path: json::string_member(krate, "path").map(PathBuf::from),
                require: strings(krate, "require"),
                exact: strings(krate, "exact"),
            })
        });
        Some(Request { crates: crates.collect::<Option<_>>()? })
    }
}

/// What the crates have. Of the types of the standard library it has only those that a crate names as its own, until
/// [`import::collect`] finds out which ones are needed.
pub struct Import {
    /// The module for the crate that is compiled.
    pub source: String,
    pub items: Vec<Item>,
    /// By names as `geom.flat.Point`, with the crate.
    pub left_out: Vec<Skipped>,
    /// Where each item is or would be, for [`marked`]: its crate, and the path there.
    names: HashMap<DefId, (usize, String)>,
}

/// A struct, an enum, a function, a trait or a `pub type` that can be there.
pub struct Item {
    /// Its place in the request.
    pub crate_: usize,
    /// In Blood, without the crate: `civil.Date`.
    pub path: String,
    /// How the wrappers name it.
    pub source: String,
    pub item: DefId,
    /// Its other paths in Blood, each with its crate.
    pub other_paths: Vec<String>,
    /// Whether [`Import::source`] has a `pub type` for it.
    pub is_generic: bool,
}

impl Item {
    /// Its name in the whole import: `geom.flat.Point`.
    pub fn name(&self, request: &Request) -> String {
        format!("{}.{}", request.crates[self.crate_].by, self.path)
    }
}

/// One way to reach something.
struct Place {
    crate_: usize,
    /// How many modules are on the way.
    depth: usize,
    path: String,
    source: String,
    item: DefId,
    kind: DefKind,
}

/// The root of each crate in the request.
pub fn roots(tcx: TyCtxt<'_>, request: &Request) -> Vec<DefId> {
    let all = tcx.module_children_local(CRATE_DEF_ID);
    let root = |krate: &Wanted| {
        let found = all.iter().filter(|child| child.ident.as_str() == krate.by).find_map(|child| child.res.mod_def_id());
        found.unwrap_or_else(|| tcx.dcx().fatal(format!("the import has no crate `{}`", krate.by)))
    };
    request.crates.iter().map(root).collect()
}

pub fn is_of_std(tcx: TyCtxt<'_>, item: DefId) -> bool {
    [sym::core, sym::alloc, sym::std].contains(&tcx.crate_name(item.krate))
}

/// What whoever adds the crate calls it: the name of its package, from the manifest over its source. rustc knows only that of
/// the library, which is `foo_bar` for `foo-bar`, and that is what is left where there is no such file.
pub fn package_of(tcx: TyCtxt<'_>, krate: CrateNum) -> String {
    let root = tcx.sess.source_map().span_to_filename(tcx.def_span(krate.as_def_id()));
    let name = match &root {
        FileName::Real(file) => package_over(file.path(RemapPathScopeComponents::DIAGNOSTICS)),
        _ => None,
    };
    name.unwrap_or_else(|| tcx.crate_name(krate).to_string())
}

/// The name in the nearest `Cargo.toml` above the file.
fn package_over(source: &Path) -> Option<String> {
    let manifest = source.ancestors().skip(1).map(|dir| dir.join("Cargo.toml")).find(|file| file.is_file())?;
    let text = std::fs::read_to_string(manifest).ok()?;
    let in_package = text.lines().map(str::trim).skip_while(|line| *line != "[package]").skip(1);
    in_package.take_while(|line| !line.starts_with('[')).find_map(|line| {
        let value = line.strip_prefix("name")?.trim_start().strip_prefix('=')?.trim_start();
        let quote = value.chars().next().filter(|c| ['"', '\''].contains(c))?;
        Some(value[1..].split_once(quote)?.0.to_string())
    })
}

pub fn read(tcx: TyCtxt<'_>, request: &Request) -> Import {
    let roots = roots(tcx, request);
    let mut import = Import { source: String::new(), items: Vec::new(), left_out: Vec::new(), names: HashMap::new() };
    let mut places: Vec<Place> = Vec::new();
    for crate_ in 0..roots.len() {
        walk(tcx, request, &roots, crate_, &mut places, &mut import.left_out);
    }
    // Of the places of one item: the crate that has it if that is in the list, then the first one, then the shortest path.
    let mut of_item: BTreeMap<(usize, usize), Vec<&Place>> = BTreeMap::new();
    let mut first: HashMap<DefId, (usize, usize)> = HashMap::new();
    for (i, place) in places.iter().enumerate() {
        let key = *first.entry(place.item).or_insert((place.crate_, i));
        of_item.entry(key).or_default().push(place);
    }
    let mut names: HashMap<DefId, (usize, String)> = HashMap::new();
    // The names for types that have another one, and those types.
    let mut renamed: Vec<(&Place, DefId)> = Vec::new();
    for mut all in of_item.into_values() {
        let is_own = |place: &Place| roots[place.crate_].krate == place.item.krate;
        all.sort_by_key(|place| (!is_own(place), place.crate_, place.depth, place.path.clone()));
        all.dedup_by_key(|place| (place.crate_, place.path.clone()));
        let (best, others) = all.split_first().expect("one at least");
        let named = |place: &Place| format!("{}.{}", request.crates[place.crate_].by, place.path);
        for other in others {
            let by = named(best);
            let reason = reasons::elsewhere(&by);
            import.left_out.push(Skipped { item: named(other), reason, instead: Some(by), methods: Vec::new() });
        }
        names.insert(best.item, (best.crate_, best.path.clone()));
        if let Some(of) = renames(tcx, best) {
            renamed.push((best, of));
            continue;
        }
        let other_paths = others.iter().map(|place| named(place)).collect();
        match taken(tcx, best) {
            Ok(is_generic) => import.items.push(Item {
                crate_: best.crate_,
                path: best.path.clone(),
                source: best.source.clone(),
                item: best.item,
                other_paths,
                is_generic,
            }),
            Err(Some(reason)) => import.left_out.push(Skipped::new(named(best), reason.into_owned())),
            Err(None) => {}
        }
    }
    for (place, of) in renamed {
        let (name, krate) = (tcx.item_name(of), tcx.crate_name(of.krate));
        let instead = names.get(&of).map(|(crate_, path)| format!("{}.{path}", request.crates[*crate_].by));
        let reason = match &instead {
            Some(by) => reasons::elsewhere(by),
            None if roots.iter().any(|root| root.krate == of.krate) => reasons::kept_private(name, krate).into_owned(),
            None => reasons::of_another_crate(name, package_of(tcx, of.krate)).into_owned(),
        };
        let item = format!("{}.{}", request.crates[place.crate_].by, place.path);
        import.left_out.push(Skipped { item, reason: reasons::settled(&reason, |_| false), instead, methods: Vec::new() });
    }
    import.items.sort_by(|a, b| (a.crate_, &a.path).cmp(&(b.crate_, &b.path)));
    for (crate_, _) in request.crates.iter().enumerate().filter(|(_, krate)| krate.path.is_some()) {
        // Nobody can reach what is new here, and a mark on it asks for it all the same.
        for (item, path) in declared(tcx, roots[crate_]) {
            names.entry(item).or_insert((crate_, path));
        }
    }
    import.source = module(tcx, &import.items);
    import.names = names;
    import
}

/// The type of a crate for which the place is only another name: `pub type Foo = Bar`. Those of the standard library have no
/// other name in an import, so there the `pub type` is as good as a `pub use`.
fn renames(tcx: TyCtxt<'_>, place: &Place) -> Option<DefId> {
    if place.kind != DefKind::TyAlias {
        return None;
    }
    match tcx.type_of(place.item).instantiate_identity().peel_refs().kind() {
        ty::Adt(adt, args) if args.non_erasable_generics().next().is_none() && !is_of_std(tcx, adt.did()) => Some(adt.did()),
        _ => None,
    }
}

/// Whether the item can be one of an import, and if so, whether it is generic. `None` if nobody has to know that it is not.
fn taken(tcx: TyCtxt<'_>, place: &Place) -> Result<bool, Option<Cow<'static, str>>> {
    let of_types = || tcx.generics_of(place.item).own_params.iter().filter(|p| !matches!(p.kind, GenericParamDefKind::Lifetime));
    match place.kind {
        DefKind::Struct | DefKind::Enum => {
            let is_number =
                |p: &ty::GenericParamDef| matches!(p.kind, GenericParamDefKind::Const { has_default: false });
            if of_types().any(is_number) {
                return Err(Some(reasons::a_constant().into()));
            }
            let is_generic = of_types().next().is_some();
            if is_generic && is_of_std(tcx, place.item) { Err(Some(reasons::OF_STD.into())) } else { Ok(is_generic) }
        }
        DefKind::Fn => Ok(false),
        DefKind::Trait if is_of_std(tcx, place.item) => Err(Some(reasons::TRAIT_OF_STD.into())),
        // The trait is no item of Blood, and its methods are some.
        DefKind::Trait => Ok(false),
        DefKind::TyAlias => {
            let of = tcx.type_of(place.item).instantiate_identity();
            let form = match *of.kind() {
                ty::Ref(_, to, _) => to,
                _ => of,
            };
            match form.kind() {
                _ if of_types().next().is_some() => Err(Some(reasons::SHORT_NAME.into())),
                ty::Adt(adt, _) if adt.is_union() => Err(Some(reasons::UNION.into())),
                // One form of a generic type, or a type of the standard library: see [`renames`].
                ty::Adt(..) => Ok(false),
                _ => Err(Some(reasons::name_for(with_no_trimmed_paths!(of.to_string())).into())),
            }
        }
        DefKind::Const { .. } => Err(Some(reasons::CONSTANT.into())),
        DefKind::Static { .. } => Err(Some(reasons::STATIC.into())),
        DefKind::Macro(_) => Err(Some(reasons::MACRO.into())),
        DefKind::Union => Err(Some(reasons::UNION.into())),
        DefKind::ForeignTy => Err(Some(reasons::OF_C.into())),
        DefKind::Variant => Err(Some(reasons::VARIANT.into())),
        DefKind::TraitAlias => Err(Some(reasons::TRAIT.into())),
        _ => Err(None),
    }
}

/// Finds everything that is public in the crate, level by level, and each module only where its path is shortest.
fn walk(
    tcx: TyCtxt<'_>,
    request: &Request,
    roots: &[DefId],
    crate_: usize,
    places: &mut Vec<Place>,
    left_out: &mut Vec<Skipped>,
) {
    let by = &request.crates[crate_].by;
    let mut seen: HashMap<DefId, String> = HashMap::from([(roots[crate_], String::new())]);
    let mut level = vec![(roots[crate_], String::new(), format!("crate::{by}"))];
    let mut depth = 0;
    while !level.is_empty() {
        let mut modules = Vec::new();
        for (module, path, source) in level {
            for child in tcx.module_children(module) {
                if let Res::PrimTy(ty) = child.res
                    && child.vis.is_public()
                    && !is_hidden(tcx, child, None)
                {
                    let dot = if path.is_empty() { "" } else { "." };
                    let item = format!("{by}.{path}{dot}{}", child.ident.name);
                    left_out.push(Skipped::new(item, reasons::name_for(ty.name_str())));
                }
                let Res::Def(kind, item) = child.res else { continue };
                if !child.vis.is_public() || matches!(kind, DefKind::Ctor(..)) || is_hidden(tcx, child, Some(item)) {
                    continue;
                }
                let dot = if path.is_empty() { "" } else { "." };
                let path = format!("{path}{dot}{}", child.ident.name);
                let source = format!("{source}::{}", child.ident);
                if kind == DefKind::Mod {
                    modules.push((item, path, source));
                } else {
                    places.push(Place { crate_, depth, path, source, item, kind });
                }
            }
        }
        modules.sort_by(|a, b| a.1.cmp(&b.1));
        modules.retain(|(module, path, _)| {
            let instead = match roots.iter().position(|root| root == module) {
                Some(other) if other != crate_ => request.crates[other].by.clone(),
                // All of it would be there, and the crates themselves are no part of this one.
                _ if module.is_crate_root() && is_of_std(tcx, *module) => {
                    left_out.push(Skipped::new(format!("{by}.{path}"), reasons::ALL_OF_STD.into()));
                    return false;
                }
                _ => match seen.get(module) {
                    Some(first) if first.is_empty() => by.clone(),
                    Some(first) => format!("{by}.{first}"),
                    None => {
                        seen.insert(*module, path.clone());
                        return true;
                    }
                },
            };
            let reason = reasons::elsewhere(&instead);
            left_out.push(Skipped { item: format!("{by}.{path}"), reason, instead: Some(instead), methods: Vec::new() });
            false
        });
        level = modules;
        depth += 1;
    }
}

/// The traits that the types of the import have from crates that are not in the list, each with the name of the package to add
/// for it. Only those that somebody who has the crate can name. `items` has the types and traits of the import.
pub fn traits_outside(tcx: TyCtxt<'_>, listed: &HashSet<CrateNum>, items: &HashSet<DefId>) -> Vec<(DefId, String)> {
    // `std` has crates of its own, and nothing in them is stable.
    let is_possible = |of: &DefId| {
        !items.contains(of) && tcx.lookup_stability(*of).is_none_or(|stability| stability.is_stable())
    };
    let is_for_some = |of: &DefId| {
        tcx.all_impls(*of).any(|one| match tcx.impl_trait_ref(one).instantiate_identity().self_ty().peel_refs().kind() {
            ty::Param(_) => true,
            ty::Adt(adt, _) => items.contains(&adt.did()),
            _ => false,
        })
    };
    let others = tcx.crates(()).iter().filter(|krate| !listed.contains(krate) && !is_of_std(tcx, krate.as_def_id()));
    let others = others.filter(|krate| **krate != LOCAL_CRATE).map(|krate| {
        let all = tcx.traits(*krate).iter().copied().filter(|of| is_possible(of) && is_for_some(of));
        (*krate, all.collect::<HashSet<_>>())
    });
    let others: Vec<_> = others.collect();
    let mut left: HashSet<DefId> = others.iter().flat_map(|(_, all)| all.iter().copied()).collect();
    let mut found = Vec::new();
    // What a crate does not show itself, another one can show: that of a crate with its `core`.
    let own = others.iter().filter(|(_, all)| !all.is_empty()).map(|(krate, _)| (*krate, true));
    for (krate, is_own) in own.chain(others.iter().map(|(krate, _)| (*krate, false))) {
        if left.is_empty() {
            break;
        }
        for of in shown_traits(tcx, krate) {
            if (!is_own || of.krate == krate) && left.remove(&of) {
                found.push((of, package_of(tcx, krate)));
            }
        }
    }
    found
}

/// The traits that can be reached from the root of the crate.
fn shown_traits(tcx: TyCtxt<'_>, krate: CrateNum) -> Vec<DefId> {
    let (mut seen, mut found) = (HashSet::from([krate.as_def_id()]), Vec::new());
    let mut modules = vec![krate.as_def_id()];
    while let Some(module) = modules.pop() {
        for child in tcx.module_children(module) {
            let Res::Def(kind @ (DefKind::Mod | DefKind::Trait), item) = child.res else { continue };
            if !child.vis.is_public() || is_of_std(tcx, item) || is_hidden(tcx, child, Some(item)) || !seen.insert(item) {
                continue;
            }
            if kind == DefKind::Mod { modules.push(item) } else { found.push(item) }
        }
    }
    found
}

/// Whether the crate hides the item, which is `None` for a number or the like, or the `pub use` that leads to it. The
/// metadata of a crate has no attributes of those.
fn is_hidden(tcx: TyCtxt<'_>, child: &ModChild, item: Option<DefId>) -> bool {
    let is_hidden_use = |by: &Reexport| match by {
        Reexport::Single(id) | Reexport::Glob(id) => is_hidden_in_source(tcx, *id, "use "),
        Reexport::ExternCrate(id) => is_hidden_in_source(tcx, *id, "extern "),
        Reexport::MacroUse | Reexport::MacroExport => false,
    };
    child.ident.as_str().starts_with("__")
        || item.is_some_and(|item| !item.is_crate_root() && tcx.is_doc_hidden(item))
        || child.reexport_chain.iter().any(is_hidden_use)
}

/// Whether `#[doc(hidden)]` stands in front of the statement with this `keyword`. Cargo has the source of every crate, and
/// where there is none, the item is as visible as its name.
fn is_hidden_in_source(tcx: TyCtxt<'_>, item: DefId, keyword: &str) -> bool {
    let (map, span) = (tcx.sess.source_map(), tcx.def_span(item));
    if span.from_expansion() {
        return false;
    }
    // The span can be that of one name in the braces.
    let (Ok(before), Ok(own)) = (map.span_to_prev_source(span), map.span_to_snippet(span)) else { return false };
    let text = before + &own;
    let Some(start) = text.rfind(keyword) else { return false };
    let rest = text[..start].trim_end();
    let mut rest = without_comments_behind(rest.strip_suffix("pub").unwrap_or(rest));
    while rest.ends_with(']')
        && let Some(start) = rest.rfind("#[")
    {
        if is_doc_hidden(&rest[start..]) {
            return true;
        }
        rest = without_comments_behind(&rest[..start]);
    }
    false
}

/// Whether the attribute is a `#[doc(..)]` with `hidden` among its arguments, as in `#[doc(inline, hidden)]`.
fn is_doc_hidden(attribute: &str) -> bool {
    let inside = attribute.strip_prefix("#[").and_then(|rest| rest.trim_start().strip_prefix("doc"));
    let inside = inside.and_then(|rest| rest.trim_start().strip_prefix('('));
    let inside = inside.and_then(|rest| rest.strip_suffix(']')?.trim_end().strip_suffix(')'));
    let Some(inside) = inside else { return false };
    // Without what is in quotes, as in `alias = "a, hidden"`.
    let inside: String = inside.split('"').step_by(2).collect();
    let mut depth = 0;
    let mut arguments = inside.split(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        c == ',' && depth == 0
    });
    arguments.any(|argument| argument.trim() == "hidden")
}

/// The source without the comments and the space at its end.
fn without_comments_behind(source: &str) -> &str {
    let mut rest = source.trim_end();
    loop {
        let line = rest.rfind('\n').map_or(0, |end| end + 1);
        // Two slashes are also in a text, as in that of an attribute.
        let is_start = |at: &usize| {
            let before = rest[line..*at].trim_end();
            before.is_empty() || before.ends_with([']', ';', '{', '}'])
        };
        let of_line = rest[line..].match_indices("//").map(|(at, _)| line + at).find(is_start);
        let of_block = || rest.rfind("/*").filter(|_| rest.ends_with("*/"));
        match of_line.or_else(of_block) {
            Some(start) => rest = rest[..start].trim_end(),
            None => return rest,
        }
    }
}

// ---- types of the standard library

/// What gives a type of `std` its name without parameters: the type itself, or for a `NonZero<u8>` the `pub type NonZeroU8`.
pub fn named_in_std(tcx: TyCtxt<'_>, ty: Ty<'_>) -> Option<DefId> {
    let ty::Adt(adt, args) = *ty.kind() else { return None };
    let did = adt.did();
    if !is_of_std(tcx, did) || adt.is_union() || tcx.is_lang_item(did, LangItem::GlobalAlloc) {
        return None;
    }
    if tcx.is_diagnostic_item(sym::NonZero, did) {
        let (ty::Int(_) | ty::Uint(_)) = args.type_at(0).kind() else { return None };
        let number = args.type_at(0).to_string();
        let name = format!("NonZero{}{}", if number.starts_with('u') { "U" } else { "I" }, &number[1..]);
        let modules = std::iter::successors(tcx.opt_parent(did), |of| tcx.opt_parent(*of));
        return modules.flat_map(|of| tcx.module_children(of)).find(|child| child.ident.as_str() == name)?.res.opt_def_id();
    }
    let is_possible = tcx.generics_of(did).own_params.is_empty()
        && tcx.type_of(did).instantiate_identity().is_sized(tcx, TypingEnv::fully_monomorphized())
        && tcx.visible_parent_map(()).contains_key(&did)
        && tcx.lookup_stability(did).is_none_or(|stability| stability.is_stable());
    is_possible.then_some(did)
}

impl Import {
    /// Adds the types of `std` in `wanted`, each with the place in the request of the crate that needs it: it is at the top of
    /// the first one. Only one crate gets new ones at a time: with them it may need more, which a later crate must not get
    /// before. Whether anything is new, also among what is left out.
    pub fn add_of_std(&mut self, tcx: TyCtxt<'_>, request: &Request, wanted: Vec<(usize, DefId)>) -> bool {
        let type_of = |item: DefId| tcx.type_of(item).skip_binder().peel_refs();
        let is_type = |item: &&Item| !matches!(tcx.def_kind(item.item), DefKind::Fn | DefKind::Trait);
        let mut known: HashSet<Ty<'_>> = self.items.iter().filter(is_type).map(|item| type_of(item.item)).collect();
        let path = |item: DefId| with_no_trimmed_paths!(tcx.def_path_str(item));
        let mut wanted: Vec<_> = wanted.into_iter().map(|(crate_, item)| (crate_, path(item), item)).collect();
        wanted.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let (count, left_out) = (self.items.len(), self.left_out.len());
        for (crate_, source, item) in wanted {
            if self.items[count..].iter().any(|new| new.crate_ != crate_) {
                break;
            }
            if !known.insert(type_of(item)) {
                continue;
            }
            let krate = &request.crates[crate_].by;
            let is_free = |name: &String| {
                let whole = format!("{krate}.{name}");
                !self.items.iter().any(|item| item.crate_ == crate_ && item.path == *name)
                    && !self.left_out.iter().any(|one| one.item == whole)
            };
            // Many a crate has an `Error` of its own, and `std::io` has one.
            let names = [Some(tcx.item_name(item).to_string()), subset::with_module(tcx, item)];
            let names: Vec<String> = names.into_iter().flatten().collect();
            match names.iter().find(|name| is_free(name)) {
                Some(path) => {
                    self.names.entry(import::behind(tcx, item)).or_insert_with(|| (crate_, path.clone()));
                    let (path, source) = (path.clone(), format!("::{source}"));
                    self.items.push(Item { crate_, path, source, item, other_paths: Vec::new(), is_generic: false });
                }
                None => {
                    let item = format!("{krate}.{}", names.last().expect("one at least"));
                    // It may have been here before.
                    if !self.left_out.iter().any(|one| one.item == item) {
                        self.left_out.push(Skipped::new(item, reasons::NAME_TAKEN.into()));
                    }
                }
            }
        }
        self.items.len() > count || self.left_out.len() > left_out
    }
}

// ---- generic types

/// The public methods of an `impl` or a trait.
fn methods(tcx: TyCtxt<'_>, of: DefId) -> Vec<DefId> {
    let all = tcx.associated_items(of).in_definition_order();
    let all = all.filter(|item| item.is_fn() && tcx.visibility(item.def_id).is_public() && !subset::is_internal(tcx, item));
    all.map(|item| item.def_id).collect()
}

/// The `impl`s of the type itself that have something for others.
fn public_impls(tcx: TyCtxt<'_>, item: DefId) -> Vec<DefId> {
    tcx.inherent_impls(item).iter().copied().filter(|of| !methods(tcx, *of).is_empty()).collect()
}

/// What each type asks of its parameters, by their numbers: names as in [`erased::known`].
type Bounds = HashMap<DefId, BTreeMap<u32, BTreeSet<&'static str>>>;

/// What a type says with these only holds for it if it cannot be there without.
const ONLY_IF_ALL_ASK: [&str; 2] = ["copy", "default"];

fn module(tcx: TyCtxt<'_>, items: &[Item]) -> String {
    let types: Vec<&Item> = items.iter().filter(|item| item.is_generic).collect();
    let mut bounds: Bounds = types.iter().map(|t| (t.item, own_bounds(tcx, t.item))).collect();
    pass_on(&given(tcx, items, &bounds), &mut bounds);
    let mut source = format!("/// Added for Blood\npub mod {MODULE} {{\n    extern crate std as rt;\n");
    let asked: BTreeSet<&str> = bounds.values().flat_map(|of| of.values().flatten().copied()).collect();
    // A bound of serde's is there only if one of the crates has serde, and then `main.rs` gives it this name.
    if asked.contains("read") || asked.contains("write") {
        writeln!(source, "    extern crate {SERDE} as serde;").unwrap();
    }
    for (i, item) in items.iter().enumerate().filter(|(_, item)| item.is_generic) {
        let (mut declared, mut used) = (Vec::new(), Vec::new());
        for p in &tcx.generics_of(item.item).own_params {
            if let GenericParamDefKind::Type { has_default: true, .. } | GenericParamDefKind::Const { .. } = p.kind {
                continue;
            }
            used.push(p.name.to_string());
            let asks = bounds[&item.item].get(&p.index).into_iter().flatten().filter_map(|name| path(name));
            let asks = asks.collect::<Vec<_>>().join(" + ");
            declared.push(if asks.is_empty() { p.name.to_string() } else { format!("{}: {asks}", p.name) });
        }
        let angle = |all: Vec<String>| if all.is_empty() { String::new() } else { format!("<{}>", all.join(", ")) };
        writeln!(source, "    pub type N{i}{} = {}{};", angle(declared), item.source, angle(used)).unwrap();
    }
    source + "}"
}

/// The trait as the module writes it, by its name as in [`erased::known`].
fn path(need: &str) -> Option<&'static str> {
    Some(match need {
        "clone" => "rt::clone::Clone",
        "copy" => "rt::marker::Copy",
        "eq" => "rt::cmp::PartialEq",
        "partial_ord" => "rt::cmp::PartialOrd",
        "ord" => "rt::cmp::Ord",
        "hash" => "rt::hash::Hash",
        "show" => "rt::fmt::Display",
        "default" => "rt::default::Default",
        // One of the crates can be called `serde`, too.
        "write" => "self::serde::Serialize",
        "read" => "self::serde::de::DeserializeOwned",
        _ => return None,
    })
}

/// What `item` itself says about its parameters.
fn asked(tcx: TyCtxt<'_>, item: DefId) -> BTreeSet<(u32, &'static str)> {
    let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
    let known = bounds.iter().filter_map(|bound| match bound.kind().skip_binder() {
        ClauseKind::Trait(of) => match of.self_ty().kind() {
            ty::Param(p) => Some((p.index, erased::known(tcx, of.def_id())?)),
            _ => None,
        },
        _ => None,
    });
    known.collect()
}

fn own_bounds(tcx: TyCtxt<'_>, item: DefId) -> BTreeMap<u32, BTreeSet<&'static str>> {
    let mut all: BTreeMap<u32, BTreeSet<&'static str>> = BTreeMap::new();
    let mut add = |(p, need): (u32, &'static str)| _ = all.entry(p).or_default().insert(need);
    asked(tcx, item).into_iter().for_each(&mut add);
    let mut of_makers: Option<BTreeSet<(u32, &'static str)>> = None;
    for of in public_impls(tcx, item) {
        let own = tcx.type_of(of).instantiate_identity();
        let ty::Adt(_, args) = own.kind() else { continue };
        // Which parameter of the type this one of the `impl` is.
        let place = |(p, need): (u32, &'static str)| {
            let at = args.iter().position(|arg| arg.as_type().is_some_and(|ty| ty.is_param(p)))?;
            Some((at as u32, need))
        };
        let asks: BTreeSet<_> = asked(tcx, of).into_iter().filter_map(place).collect();
        asks.iter().filter(|(_, need)| !ONLY_IF_ALL_ASK.contains(need)).for_each(|one| add(*one));
        for method in methods(tcx, of) {
            let result = tcx.fn_sig(method).instantiate_identity().skip_binder().output();
            let is_made = result.walk().any(|part| part.as_type() == Some(own));
            if !tcx.associated_item(method).is_method() && is_made {
                let asks: BTreeSet<_> = asks.iter().copied().chain(asked(tcx, method).into_iter().filter_map(place)).collect();
                match &mut of_makers {
                    Some(all) => all.retain(|one| asks.contains(one)),
                    None => of_makers = Some(asks),
                }
            }
        }
    }
    of_makers.into_iter().flatten().filter(|(_, need)| ONLY_IF_ALL_ASK.contains(need)).for_each(add);
    all
}

/// That a parameter of one type is one of another type, which a method of the first gives.
struct Given {
    from: (DefId, u32),
    to: (DefId, u32),
}

/// What the methods of the types give, their own and those of the traits that an import knows.
fn given(tcx: TyCtxt<'_>, items: &[Item], types: &Bounds) -> Vec<Given> {
    let mut found = Vec::new();
    for item in types.keys() {
        // What `variant` gives: see [`traits::VARIANT`].
        if let DefKind::Enum = tcx.def_kind(*item) {
            let own = tcx.type_of(*item).instantiate_identity();
            for field in tcx.adt_def(*item).all_fields() {
                add_given(tcx, *item, own, tcx.type_of(field.did).instantiate_identity(), types, &mut found);
            }
        }
        for of in public_impls(tcx, *item) {
            let own = tcx.type_of(of).instantiate_identity();
            for method in methods(tcx, of) {
                let result = tcx.fn_sig(method).instantiate_identity();
                add_given(tcx, method, own, tcx.liberate_late_bound_regions(method, result).output(), types, &mut found);
            }
        }
    }
    for OfTrait { within, own, signature } in of_traits(tcx, items, &|item| types.contains_key(&item)) {
        let result = *signature.last().expect("a function has a result");
        add_given(tcx, within, own, result, types, &mut found);
    }
    found
}

/// A method that a type has from an `impl` of a trait.
struct OfTrait<'tcx> {
    /// The `impl`.
    within: DefId,
    own: Ty<'tcx>,
    /// The parameters and the result, in which `Self::Item` and the like are still to be found out.
    signature: &'tcx [Ty<'tcx>],
}

/// The methods of the traits that an import knows, for the types that `is_wanted` names.
fn of_traits<'tcx>(tcx: TyCtxt<'tcx>, items: &[Item], is_wanted: &dyn Fn(DefId) -> bool) -> Vec<OfTrait<'tcx>> {
    let of_crates = items.iter().filter(|item| tcx.def_kind(item.item) == DefKind::Trait).map(|item| item.item);
    let of_std = import::offered_of_std(tcx);
    let all = of_crates.chain(of_std).flat_map(|of| methods(tcx, of));
    let mut found = Vec::new();
    for method in all.chain(traits::known(tcx).into_iter().map(|(method, _)| method)) {
        for within in tcx.all_impls(tcx.parent(method)) {
            let header = tcx.impl_trait_ref(within).instantiate_identity();
            let own = header.self_ty().peel_refs();
            if own.ty_adt_def().is_some_and(|adt| is_wanted(adt.did())) {
                // As the trait declares it, so a method that the `impl` does not write is one like the others.
                let args = ty::GenericArgs::identity_for_item(tcx, method).rebase_onto(tcx, header.def_id, header.args);
                let signature = tcx.liberate_late_bound_regions(method, tcx.fn_sig(method).instantiate(tcx, args));
                found.push(OfTrait { within, own, signature: signature.inputs_and_output.as_slice() });
            }
        }
    }
    found
}

/// Adds what is in the `result` of a method of the type `own`. In `within` its `Self::Item` and the like have a meaning.
fn add_given<'tcx>(tcx: TyCtxt<'tcx>, within: DefId, own: Ty<'tcx>, result: Ty<'tcx>, types: &Bounds, found: &mut Vec<Given>) {
    let ty::Adt(from, own) = own.kind() else { return };
    let env = TypingEnv::non_body_analysis(tcx, within);
    let result = tcx.try_normalize_erasing_regions(env, result).unwrap_or(result);
    for part in result.walk().filter_map(|part| part.as_type()) {
        let ty::Adt(to, args) = part.kind() else { continue };
        if to.did() == from.did() || !types.contains_key(&to.did()) {
            continue;
        }
        for (i, arg) in args.iter().enumerate() {
            if matches!(arg.as_type().map(Ty::kind), Some(ty::Param(_)))
                && let Some(at) = own.iter().position(|from| from == arg)
            {
                found.push(Given { from: (from.did(), at as u32), to: (to.did(), i as u32) });
            }
        }
    }
}

/// Gives the bounds of each type to what its methods give, and that gives them on.
fn pass_on(given: &[Given], bounds: &mut Bounds) {
    let mut is_new = true;
    while is_new {
        is_new = false;
        for Given { from, to } in given {
            let more = bounds[&from.0].get(&from.1).cloned().unwrap_or_default();
            let all = bounds.get_mut(&to.0).expect("it is there").entry(to.1).or_default();
            let count = all.len();
            all.extend(more);
            is_new |= all.len() > count;
        }
    }
}

// ---- marks

/// What a crate on this machine marks with `blood::visible`: as good as `require`.
pub struct Mark {
    pub crate_: usize,
    /// By the names of Rust, but for the methods of [`traits::METHODS`].
    pub path: String,
    pub item: DefId,
}

/// Everything that the modules of the crate declare, other modules too, public or not, with its path in the crate.
fn declared(tcx: TyCtxt<'_>, root: DefId) -> Vec<(DefId, String)> {
    let mut found = Vec::new();
    let mut modules = vec![(root, String::new())];
    while let Some((module, path)) = modules.pop() {
        for child in tcx.module_children(module).iter().filter(|child| child.reexport_chain.is_empty()) {
            let Res::Def(kind, item) = child.res else { continue };
            if item.krate != root.krate || matches!(kind, DefKind::Ctor(..)) {
                continue;
            }
            let path = format!("{path}{}{}", if path.is_empty() { "" } else { "." }, child.ident.name);
            if kind == DefKind::Mod {
                modules.push((item, path.clone()));
            }
            found.push((item, path));
        }
    }
    found
}

/// The marks on the items that have a name, and on what the items have. Whether any of it can be there is not asked here.
pub fn marked(tcx: TyCtxt<'_>, request: &Request, import: &Import) -> Vec<Mark> {
    let (roots, names) = (roots(tcx, request), &import.names);
    let mark = [Symbol::intern("blood"), Symbol::intern("visible")];
    let is_marked = |item: DefId| tcx.get_attrs_by_path(item, &mark).next().is_some();
    let local = request.crates.iter().zip(roots).filter(|(krate, _)| krate.path.is_some());
    let local: HashSet<_> = local.map(|(_, root)| root.krate).collect();
    let known = traits::known(tcx);
    let mut found = Vec::new();
    let add_parts = |owner: DefId, of: DefId, found: &mut Vec<Mark>| {
        let Some((crate_, path)) = names.get(&owner) else { return };
        for part in tcx.associated_items(of).in_definition_order().filter(|part| is_marked(part.def_id)) {
            let Some(name) = part.opt_name() else { continue };
            let declared = part.trait_item_def_id();
            let known = known.iter().find(|(method, _)| Some(*method) == declared).map(|(_, name)| *name);
            let path = format!("{path}.{}", known.unwrap_or(name.as_str()));
            found.push(Mark { crate_: *crate_, path, item: part.def_id });
        }
    };
    for (item, (crate_, path)) in names.iter().filter(|(item, _)| local.contains(&item.krate)) {
        if is_marked(*item) {
            found.push(Mark { crate_: *crate_, path: path.clone(), item: *item });
        }
        match tcx.def_kind(*item) {
            DefKind::Struct | DefKind::Enum | DefKind::Union => {
                tcx.inherent_impls(*item).iter().for_each(|of| add_parts(*item, *of, &mut found));
            }
            DefKind::Trait => add_parts(*item, *item, &mut found),
            _ => {}
        }
    }
    for of in local.iter().flat_map(|krate| tcx.trait_impls_in_crate(*krate)) {
        let for_type = tcx.impl_trait_ref(*of).instantiate_identity().self_ty().peel_refs();
        if let Some(adt) = for_type.ty_adt_def() {
            add_parts(adt.did(), *of, &mut found);
        }
    }
    found
}
