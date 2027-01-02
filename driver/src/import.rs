//! An import: crates as they are, without a mark in them. What cannot cross is left out with its reason, and stops nothing.
//!
//! The items of [`crate::reader`] take the place of the marks. A type that turns out to be impossible changes what the
//! others can do, so [`collect`] begins again without it, until nothing new is refused. And it begins again with each type
//! of the standard library that something has turned out to need, until nothing needs another one. What only the finished library
//! shows, `main.rs` finds and gives to the next [`collect`] as `without`.

use crate::erased;
use crate::generic;
use crate::given::Added;
use crate::kinds::own_trait;
use crate::kinds::exact::make as exact;
use crate::marks::{self, ExposedFunction, ExposedType, Marked, Methods};
use crate::reader::{self, Import, Item, MODULE, Mark, Request};
use crate::reasons;
use crate::subset::{self, Collector, Crate, Function, Has, Shape, Skipped, Stopped};
use crate::traits;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, DefPathHash};
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::Symbol;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// What the collector has to know about an import.
pub struct Context {
    /// Items that the whole library cannot have, by their names, with the reasons.
    pub without: BTreeMap<String, String>,
    /// The types that are not there, each with its own reason.
    gone: HashMap<DefId, String>,
    items: HashSet<DefId>,
    /// The roots of the crates in the list.
    roots: Vec<DefId>,
    /// The types of the standard library that the collector has asked for and that are not there, by what names them in
    /// [`reader::named_in_std`], each with the crate that it was for.
    wanted: RefCell<Vec<(String, DefId)>>,
}

impl Context {
    /// Whether the type is not there, whatever its parameters are.
    pub fn is_missing(&self, tcx: TyCtxt<'_>, item: DefId) -> bool {
        self.gone.contains_key(&item) || !self.items.contains(&item) && !reader::is_of_std(tcx, item)
    }

    /// Notes that `within` could do more if the type were there. Only one of the standard library can still become an item.
    pub fn ask(&self, tcx: TyCtxt<'_>, within: &str, ty: Ty<'_>) {
        if let Some(item) = reader::named_in_std(tcx, ty) {
            let one = (within.to_string(), item);
            let mut wanted = self.wanted.borrow_mut();
            if !wanted.contains(&one) {
                wanted.push(one);
            }
        }
    }

    /// Why there is nothing in Blood for the type.
    pub fn why_missing(&self, tcx: TyCtxt<'_>, item: DefId) -> Cow<'static, str> {
        let (name, krate) = (tcx.item_name(item), tcx.crate_name(item.krate));
        if let Some(reason) = self.gone.get(&item) {
            reasons::not_imported(name, reason)
        } else if reader::named_in_std(tcx, tcx.type_of(item).skip_binder()).is_some() {
            reasons::not_used(name)
        } else if !self.is_missing(tcx, item) {
            reasons::no_name().into()
        } else if self.roots.iter().any(|root| root.krate == item.krate) {
            reasons::kept_private(name, krate)
        } else {
            reasons::of_another_crate(name, reader::package_of(tcx, item.krate))
        }
    }
}

/// The crates of the import as the one library that they are.
pub struct Library {
    /// Every name in it begins with the crate: `geom.flat.Point`.
    pub krate: Crate,
    /// The types that can have a method, each with what it is called in every run of the compiler.
    types: Vec<(String, DefPathHash)>,
    /// What the crates themselves ask for.
    marked: Vec<Mark>,
}

/// A problem in the finished library: see [`crate::told_apart`] and [`crate::makers`].
pub struct Culprit {
    /// The symbols of the wrappers that lead to it.
    pub wrappers: BTreeSet<String>,
    /// The types that it is about.
    pub types: Vec<DefPathHash>,
    /// What to tell the user if nothing helps.
    pub what: String,
    pub reason: &'static str,
}

/// The structs and enums in the arguments of a function.
pub fn types_in<'tcx>(tcx: TyCtxt<'tcx>, args: ty::GenericArgsRef<'tcx>) -> Vec<DefPathHash> {
    let parts = args.iter().flat_map(|arg| arg.walk()).filter_map(|part| part.as_type()?.ty_adt_def());
    parts.map(|adt| tcx.def_path_hash(adt.did())).collect()
}

/// The traits of the standard library whose methods no type gets, with the reason. All others are there, whichever they are.
/// `None`: something else stands for it, so nobody has to miss it. Of those with a method in [`crate::traits::METHODS`] that
/// one is there, and what their other methods do follows from it: `max` from `cmp`, `clone_from` from `duplicate`.
///
/// A trait without stable methods needs no place here: it has nothing that could be missing.
const NOT_OFFERED: [(&str, Option<&str>); 15] = [
    ("clone::Clone", None),
    ("cmp::Ord", None),
    ("default::Default", None),
    ("fmt::Debug", None),
    ("fmt::Display", None),
    ("hash::Hash", None),
    ("str::FromStr", None),
    // The end of a value in Blood, and nobody may call it.
    ("ops::Drop", None),
    ("fmt::Binary", Some(reasons::FORMATS)),
    ("fmt::LowerExp", Some(reasons::FORMATS)),
    ("fmt::LowerHex", Some(reasons::FORMATS)),
    ("fmt::Octal", Some(reasons::FORMATS)),
    ("fmt::Pointer", Some(reasons::FORMATS)),
    ("fmt::UpperExp", Some(reasons::FORMATS)),
    ("fmt::UpperHex", Some(reasons::FORMATS)),
];

/// A trait whose methods the types of the import get, and the types that an `impl` of it is for.
struct Offer {
    of: DefId,
    /// The place in the request of the crate that the trait belongs to. `None` for one of the standard library, or of a crate
    /// that is not in the list.
    crate_: Option<usize>,
    /// The package of a crate that is not in the list. No type gets the methods.
    to_add: Option<String>,
    source: String,
    types: HashSet<DefId>,
    /// Whether an `impl` is for every type with some bounds. Those of the standard library give nothing new: behind each is
    /// another trait that the type has, as `From` behind `Into`, or the value itself, as with `Borrow<T> for T`.
    is_for_any: bool,
    /// Why no type gets its methods, if it is so: see [`NOT_OFFERED`].
    why_not: Option<&'static str>,
    /// Of a trait of the standard library: the types of crates in its parameters, each with the one that an `impl`
    /// is for and that is none of the import.
    with: Vec<(DefId, String)>,
}

/// Describes all that can cross, but for the items in `without`.
pub fn collect(tcx: TyCtxt<'_>, request: &Request, mut import: Import, without: &BTreeMap<String, String>) -> Library {
    own_trait::take::find(tcx);
    loop {
        let (krate, types, wanted) = described(tcx, request, &import, without);
        if !import.add_of_std(tcx, request, wanted) {
            return Library { krate, types, marked: reader::marked(tcx, request, &import) };
        }
    }
}

/// What [`described`] finds: the crates, as in [`Library::krate`] and [`Library::types`], and the types of the standard
/// library that they need besides those in the import, each with the place of its crate in the request.
type Described = (Crate, Vec<(String, DefPathHash)>, Vec<(usize, DefId)>);

/// Describes the crates with the items that the import has now.
fn described(tcx: TyCtxt<'_>, request: &Request, import: &Import, without: &BTreeMap<String, String>) -> Described {
    let mut skipped: Vec<Skipped> = import.left_out.iter().cloned().collect();
    let aliases = aliases(tcx);
    let offers = offers(tcx, request, import);
    let of_import = offers.iter().filter(|offer| offer.to_add.is_none());
    let mut paths: HashMap<DefId, String> = of_import.map(|offer| (offer.of, offer.source.clone())).collect();
    for (i, item) in import.items.iter().enumerate() {
        paths.insert(item.item, item.source.clone());
        if item.is_generic {
            paths.insert(aliases[&i], format!("crate::{MODULE}::N{i}"));
        }
    }
    let exact = exact_sizes(tcx, request);
    let named = |item: &Item| item.name(request);
    let marked = |is_there: &dyn Fn(&Item) -> bool, traits: &HashMap<String, Vec<DefId>>| {
        let mut marked = Marked {
            types: Vec::new(),
            bare: Vec::new(),
            functions: Vec::new(),
            stand_ins: Vec::new(),
            block_on: None,
            enter: None,
            spawn: None,
            exact: exact.clone(),
        };
        for (i, item) in import.items.iter().enumerate().filter(|(_, item)| is_there(item)) {
            let (name, span) = (Symbol::intern(&named(item)), tcx.def_span(item.item));
            match tcx.def_kind(item.item) {
                DefKind::Fn => marked.functions.push(ExposedFunction {
                    with: Vec::new(),
                    item: item.item,
                    name,
                    exposed_as: name,
                    span,
                }),
                DefKind::Trait => {}
                kind => {
                    let alias = match kind {
                        DefKind::TyAlias => Some(item.item),
                        _ => aliases.get(&i).copied(),
                    };
                    let form = alias.map(|alias| (alias, tcx.type_of(alias).instantiate_identity()));
                    let pointer = form.and_then(|(alias, ty)| marks::pointer(tcx, alias, ty));
                    let to = pointer.map(|(_, to)| to).or(form.map(|(_, ty)| ty)).and_then(|ty| ty.ty_adt_def());
                    let own = alias.map(|alias| tcx.generics_of(alias).own_params.iter()).into_iter().flatten();
                    let own = own.filter(|p| matches!(p.kind, ty::GenericParamDefKind::Type { .. }));
                    let elements: Vec<Symbol> = own.map(|p| p.name).collect();
                    marked.types.push(ExposedType {
                        item: to.map_or(item.item, |adt| adt.did()),
                        pointer: pointer.map(|(pointer, _)| pointer),
                        alias,
                        name,
                        span,
                        methods: Methods::Possible,
                        traits: traits.get(name.as_str()).cloned().unwrap_or_default(),
                        is_exact: !elements.is_empty() && !request.crates[item.crate_].exact.is_empty(),
                        elements,
                        with: Vec::new(),
                        is_data: false,
                        has_owner: false,
                        is_given: false,
                    });
                }
            }
        }
        marked
    };
    let mut context = Context {
        without: without.clone(),
        gone: HashMap::new(),
        items: import.items.iter().map(|item| item.item).collect(),
        roots: reader::roots(tcx, request),
        wanted: RefCell::default(),
    };

    // By name, with the reason and the path of what is there instead.
    let mut gone: BTreeMap<String, Skipped> = BTreeMap::new();
    let is_type = |item: &Item| !matches!(tcx.def_kind(item.item), DefKind::Fn | DefKind::Trait);
    for item in import.items.iter() {
        let name = named(item);
        if tcx.def_kind(item.item) == DefKind::Trait {
            gone.insert(name.clone(), Skipped::new(name, reasons::TRAIT.into()));
        } else if let Some(reason) = without.get(&name).filter(|_| is_type(item)) {
            gone.insert(name.clone(), Skipped::new(name, reason.clone()));
        }
    }
    // What Blood has anyway may have no second name: then it would be an object wherever it stands.
    let is_of_std = |item: &Item| is_type(item) && reader::is_of_std(tcx, behind(tcx, item.item));
    let others = marked(&|item| !gone.contains_key(&named(item)) && !is_of_std(item), &HashMap::new());
    let all = marked(&|item| !gone.contains_key(&named(item)), &HashMap::new());
    let collector = Collector::for_import(tcx, paths.clone(), &others, &context);
    for item in import.items.iter().filter(|item| is_of_std(item)) {
        let t = all.types.iter().find(|t| t.name.as_str() == named(item));
        if t.is_some_and(|t| collector.is_known_to_blood(t.ty(tcx))) {
            let reason = reasons::crosses_anyway().into();
            // Nobody has asked for a name of a text or a number.
            if item.item.krate != behind(tcx, item.item).krate || !item.other_paths.is_empty() {
                skipped.push(Skipped::new(named(item), reason));
            }
            gone.insert(named(item), Skipped::new(String::new(), String::new()));
        }
    }
    // Two names for one type: that of the first crate is it, and there the shortest path.
    let mut first: HashMap<Ty<'_>, String> = HashMap::new();
    let mut by_length: Vec<&ExposedType> = all.types.iter().filter(|t| !gone.contains_key(t.name.as_str())).collect();
    let place = |t: &ExposedType| request.crates.iter().position(|krate| t.name.as_str().split('.').next() == Some(&krate.by));
    // Of names of one length, the order of the items stays.
    by_length.sort_by_key(|t| (place(t), t.name.as_str().matches('.').count()));
    for t in by_length {
        let ty = tcx.erase_and_anonymize_regions(t.ty(tcx));
        match first.get(&ty) {
            Some(other) => {
                let (item, reason) = (t.name.to_string(), reasons::elsewhere(other));
                gone.insert(item.clone(), Skipped { item, reason, instead: Some(other.clone()), methods: Vec::new() });
            }
            None => _ = first.insert(ty, t.name.to_string()),
        }
    }
    let collector = Collector::for_import(tcx, paths.clone(), &all, &context);
    let mut traits: HashMap<String, Vec<DefId>> = HashMap::new();
    // The types that have something of each trait, be it a reason.
    let mut users: HashMap<DefId, Vec<String>> = HashMap::new();
    for t in all.types.iter().filter(|t| !gone.contains_key(t.name.as_str())) {
        for offer in &offers {
            let is_for_it = offer.types.contains(&t.item);
            let methods = || offered_methods(tcx, offer.of);
            // Blood has no form for these, whether the type has the trait for all its parameters or for some.
            let rest = || if reader::is_of_std(tcx, offer.of) { Vec::new() } else { without_form(tcx, offer.of) };
            let whole = |reason: &str| {
                let item = format!("{}::{}", t.name, tcx.item_name(offer.of));
                let names = methods().into_iter().chain(rest().into_iter().map(|(name, _)| name));
                Skipped { methods: names.collect(), ..Skipped::new(item, reason.into()) }
            };
            if let Some((_, other)) = offer.with.iter().find(|(with, _)| *with == t.item) {
                skipped.push(whole(&reasons::trait_of_other_type(other)));
            }
            if let Some(reason) = offer.why_not {
                skipped.extend(is_for_it.then(|| whole(reason)));
                continue;
            }
            if !is_for_it && !offer.is_for_any {
                continue;
            }
            let has = collector.has_trait(t, offer.of);
            if let Some(package) = &offer.to_add {
                // What a crate has for all types or their borrows, nobody looks for at a type of the standard library.
                if !is_for_it && reader::is_of_std(tcx, t.item) {
                    continue;
                }
                let reason = match has {
                    Has::Yes | Has::Open if is_for_it => reasons::trait_to_add(package),
                    Has::Yes | Has::Open => reasons::trait_of_another_crate(package),
                    Has::No if is_for_it || generic::holds_for_some(tcx, t, offer.of) => reasons::WHOLE_TRAIT_FOR_SOME.into(),
                    Has::No if generic::holds_for_some_borrow(tcx, t, offer.of) => {
                        reasons::trait_of_borrows(tcx.item_name(offer.of))
                    }
                    Has::No => continue,
                };
                skipped.push(whole(&reason));
                continue;
            }
            // The crate that shows both has them, wherever they are defined.
            let of_another = offer.crate_.filter(|crate_| !is_for_it && Some(*crate_) != place(t));
            if let Some(crate_) = of_another.filter(|_| has == Has::Yes) {
                skipped.push(whole(&reasons::trait_of_another_crate(&request.crates[crate_].by)));
                users.entry(offer.of).or_default().push(t.name.to_string());
            } else if has == Has::Yes {
                traits.entry(t.name.to_string()).or_default().push(offer.of);
                users.entry(offer.of).or_default().push(t.name.to_string());
                skipped.extend(rest().into_iter().map(|(name, why)| Skipped::new(format!("{}::{name}", t.name), why.into())));
            // Of a type of the standard library nobody asks for every trait that it has for other parameters.
            } else if !reader::is_of_std(tcx, t.item) {
                let methods = methods();
                if reader::is_of_std(tcx, offer.of) && methods.len() > 1 {
                    skipped.push(whole(reasons::WHOLE_TRAIT_FOR_SOME));
                    continue;
                }
                let name = tcx.item_name(offer.of);
                let reason = match has {
                    Has::Open if !is_for_it => reasons::trait_left_open(name),
                    // Most types have nothing to do with an `impl` for all that meet its bounds.
                    _ if is_for_it || generic::holds_for_some(tcx, t, offer.of) => reasons::trait_for_some(name),
                    _ if generic::holds_for_some_borrow(tcx, t, offer.of) => reasons::trait_of_borrows(name),
                    _ => continue,
                };
                users.entry(offer.of).or_default().push(t.name.to_string());
                skipped.extend(rest().into_iter().map(|(name, why)| Skipped::new(format!("{}::{name}", t.name), why.into())));
                skipped.extend(methods.iter().map(|m| Skipped::new(format!("{}::{m}", t.name), reason.clone())));
            }
        }
        // Of the traits with a method in the table, those that are not offered have nothing else to say so.
        for (of, name, is_borrow) in traits::only_in_table(tcx, t).filter(|_| !reader::is_of_std(tcx, t.item)) {
            let of = tcx.item_name(of);
            let reason = if is_borrow { reasons::trait_of_borrows(of) } else { reasons::trait_for_some(of) };
            skipped.push(Skipped::new(format!("{}::{name}", t.name), reason));
        }
    }

    let crates: Vec<String> = request.crates.iter().map(|krate| format!("{}.", krate.by)).collect();
    let is_name = |word: &str| crates.iter().any(|krate| word.len() > krate.len() && word.starts_with(krate));
    let (mut krate, types) = loop {
        for item in import.items.iter().filter(|item| is_type(item) && tcx.def_kind(item.item) != DefKind::TyAlias) {
            // A `NonZero` is there as several types.
            if let Some(one) = gone.get(&named(item)).filter(|one| !one.reason.is_empty() && !reader::is_of_std(tcx, item.item)) {
                context.gone.insert(item.item, one.reason.clone());
            }
        }
        let marked = marked(&|item| !gone.contains_key(&named(item)), &traits);
        match subset::describe(Collector::for_import(tcx, paths.clone(), &marked, &context), &marked, &Added::default()) {
            Ok(krate) => {
                let types = marked.types.iter().map(|t| (t.name.to_string(), tcx.def_path_hash(t.item)));
                break (krate, types.collect::<Vec<_>>());
            }
            Err(Stopped::Unnamed(_)) => unreachable!("an import names nothing"),
            Err(Stopped::Refused(refused)) => {
                let count = gone.len();
                for (name, reason) in &refused {
                    let t = marked.types.iter().find(|t| t.name.as_str() == name);
                    let elements = t.map(|t| &t.elements[..]).unwrap_or_default();
                    let reason = reasons::settled(&erased::readable(reason.clone(), elements), is_name);
                    if t.is_some() {
                        gone.entry(name.clone()).or_insert(Skipped::new(name.clone(), reason));
                    }
                }
                if gone.len() == count {
                    let (name, reason) = &refused[0];
                    tcx.dcx().fatal(format!("the import cannot do without `{name}`, which {reason}"));
                }
            }
        }
    };
    for one in &mut krate.skipped {
        one.reason = reasons::settled(&one.reason, is_name);
    }
    for item in import.items.iter().filter(|item| tcx.def_kind(item.item) == DefKind::Trait) {
        let has_user = users.get(&item.item).is_some_and(|all| all.iter().any(|t| !gone.contains_key(t)));
        if let Some(one) = gone.get_mut(&named(item)).filter(|_| !has_user) {
            one.reason = reasons::TRAIT_OF_NOBODY.into();
        }
    }
    // Of a type that is not there, its own reason says enough.
    skipped.retain(|one| one.item.split_once("::").is_none_or(|(owner, _)| !gone.contains_key(owner)));
    krate.skipped.extend(skipped);
    krate.skipped.extend(gone.into_values().filter(|one| !one.item.is_empty()));
    // One entry says all: the same method can be there for several `impl`s. But two crates can have a trait of one name.
    let mut seen = HashSet::new();
    krate.skipped.retain(|one| seen.insert((one.item.clone(), (!one.methods.is_empty()).then(|| one.reason.clone()))));
    krate.skipped.sort_by(|a, b| a.item.cmp(&b.item));
    let wanted = context.wanted.take();
    let collector = Collector::for_import(tcx, paths, &others, &context);
    let wanted = wanted.into_iter().filter(|(_, item)| !collector.is_known_to_blood(tcx.type_of(*item).skip_binder()));
    let place = |within: &str| crates.iter().position(|krate| krate == within).expect("it is in the list");
    let wanted = wanted.map(|(within, item)| (place(&within), item)).collect();
    (krate, types, wanted)
}

/// The type that the item is or stands for, without its parameters.
pub fn behind(tcx: TyCtxt<'_>, item: DefId) -> DefId {
    match tcx.def_kind(item) {
        DefKind::TyAlias => tcx.type_of(item).skip_binder().peel_refs().ty_adt_def().map_or(item, |adt| adt.did()),
        _ => item,
    }
}

/// The `pub type`s of [`MODULE`], by the numbers of their items.
fn aliases(tcx: TyCtxt<'_>) -> HashMap<usize, DefId> {
    let all = tcx.module_children_local(CRATE_DEF_ID).iter();
    let module = all.filter(|child| child.ident.as_str() == MODULE).find_map(|child| child.res.mod_def_id());
    let module = module.expect("the driver has added it").expect_local();
    let number = |name: &str| name.strip_prefix('N')?.parse().ok();
    let types = tcx.module_children_local(module).iter();
    types.filter_map(|child| Some((number(child.ident.as_str())?, child.res.opt_def_id()?))).collect()
}

/// The traits of the standard library that somebody can name and that have methods, each with its path there and why no type
/// gets them, in the order of the paths. Without those that something else stands for.
fn traits_of_std(tcx: TyCtxt<'_>) -> Vec<(DefId, String, Option<&'static str>)> {
    let std = tcx.crates(()).iter().filter(|krate| reader::is_of_std(tcx, krate.as_def_id()));
    let is_there = |of: &DefId| {
        tcx.visible_parent_map(()).contains_key(of)
            && tcx.lookup_stability(*of).is_none_or(|stability| stability.is_stable())
            && !offered_methods(tcx, *of).is_empty()
    };
    let all = std.flat_map(|krate| tcx.traits(*krate)).copied().filter(is_there).filter_map(|of| {
        let path = with_no_trimmed_paths!(tcx.def_path_str(of));
        // What `core` and `alloc` have is in `std`, too.
        let path = path.split_once("::")?.1.to_string();
        match NOT_OFFERED.iter().find(|(other, _)| *other == path) {
            Some((_, None)) => None,
            Some((_, why_not)) => Some((of, path, *why_not)),
            None => Some((of, path, None)),
        }
    });
    let mut all: Vec<_> = all.collect();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all
}

/// Those whose methods a type gets.
pub fn offered_of_std(tcx: TyCtxt<'_>) -> Vec<DefId> {
    traits_of_std(tcx).into_iter().filter(|(.., why_not)| why_not.is_none()).map(|(of, ..)| of).collect()
}

/// The names of the methods of a trait that an import takes notice of.
fn offered_methods(tcx: TyCtxt<'_>, of: DefId) -> Vec<Symbol> {
    let methods = tcx.associated_items(of).in_definition_order().filter(|item| item.is_fn());
    methods.filter(|item| !subset::is_internal(tcx, item)).map(|item| item.name()).collect()
}

/// What a trait has besides methods, each with the reason why it is not there.
fn without_form(tcx: TyCtxt<'_>, of: DefId) -> Vec<(Symbol, &'static str)> {
    let all = tcx.associated_items(of).in_definition_order().filter(|item| !item.is_fn());
    let all = all.filter(|item| item.opt_name().is_some() && !subset::is_internal(tcx, item));
    let why = |item: &ty::AssocItem| if item.is_type() { reasons::TYPE_IN_TRAIT } else { reasons::CONSTANT };
    all.map(|item| (item.name(), why(item))).collect()
}

fn offers(tcx: TyCtxt<'_>, request: &Request, import: &Import) -> Vec<Offer> {
    let of_crates = import.items.iter().filter(|item| tcx.def_kind(item.item) == DefKind::Trait);
    let of_crates = of_crates.map(|item| (item.item, Some(item.crate_), None, item.source.clone(), None));
    let of_std = traits_of_std(tcx).into_iter();
    let of_std = of_std.map(|(of, path, why_not)| (of, None, None, format!("rt::{path}"), why_not));
    let listed: HashSet<_> = reader::roots(tcx, request).iter().map(|root| root.krate).collect();
    let items: HashSet<DefId> = import.items.iter().map(|item| behind(tcx, item.item)).collect();
    let has_parts = |of: DefId| !offered_methods(tcx, of).is_empty() || !without_form(tcx, of).is_empty();
    let outside = reader::traits_outside(tcx, &listed, &items).into_iter().filter(|(of, _)| has_parts(*of));
    let outside = outside.map(|(of, package)| (of, None, Some(package), String::new(), None));
    // Those of the crates first: if two have a method of one name, it is that of the crate.
    let all = of_crates.chain(of_std).chain(outside).map(|(of, crate_, to_add, source, why_not)| {
        let (types, with) = (HashSet::new(), Vec::new());
        let mut offer = Offer { of, crate_, to_add, source, types, is_for_any: false, why_not, with };
        for one in tcx.all_impls(of).filter(|one| tcx.impl_polarity(*one) == ty::ImplPolarity::Positive) {
            let header = tcx.impl_trait_ref(one).instantiate_identity();
            let for_type = header.self_ty();
            let is_any = matches!(for_type.peel_refs().kind(), ty::Param(_));
            let own = for_type.peel_refs().ty_adt_def().map(|adt| adt.did());
            offer.is_for_any |= is_any && !reader::is_of_std(tcx, of);
            offer.types.extend(own);
            // What the import has gets the methods itself, and what else a crate of the list has is its own affair.
            let is_elsewhere = own.is_none_or(|own| !items.contains(&own) && !listed.contains(&own.krate));
            if reader::is_of_std(tcx, of) && !is_any && is_elsewhere {
                let with = header.args.types().skip(1).filter_map(|ty| ty.peel_refs().ty_adt_def());
                let with = with.filter(|adt| !reader::is_of_std(tcx, adt.did()));
                offer.with.extend(with.map(|adt| (adt.did(), for_type.to_string())));
            }
        }
        offer
    });
    all.collect()
}

fn exact_sizes(tcx: TyCtxt<'_>, request: &Request) -> BTreeSet<usize> {
    let size = |name: &String| {
        exact::size(name).unwrap_or_else(|| {
            tcx.dcx().fatal(format!("`{name}` can't be in `exact`: only whole numbers like `u64` can"))
        })
    };
    request.crates.iter().flat_map(|krate| &krate.exact).map(size).collect()
}

impl Library {
    /// Reports what the request and the crates themselves ask for and is not there.
    pub fn check_required(&self, tcx: TyCtxt<'_>, request: &Request) {
        let listed = request.crates.iter().enumerate();
        let listed = listed.flat_map(|(i, krate)| krate.require.iter().map(move |path| (i, path.replace("::", "."))));
        let all: BTreeSet<_> = listed.chain(self.marked.iter().map(|mark| self.meant(request, mark))).collect();
        for (crate_, path) in all {
            let krate = &request.crates[crate_];
            let name = format!("{}.{path}", krate.by);
            if self.has(&name) {
                continue;
            }
            // A method of a type that is not there is none itself.
            let owner = name.rsplit_once('.').map(|(owner, _)| owner).filter(|owner| owner.contains('.'));
            let left_out = |name: &str| self.krate.skipped.iter().find(|one| one.item.replace("::", ".") == name);
            let is_gone = |one: &&Skipped| !self.types.iter().any(|(t, _)| *t == one.item);
            // A trait can speak for its methods.
            let of_trait = || {
                let (owner, method) = name.rsplit_once('.')?;
                let is_it = |one: &&Skipped| {
                    let of = one.item.split_once("::").map(|(of, _)| of);
                    of == Some(owner) && one.methods.iter().any(|name| name.as_str() == method)
                };
                self.krate.skipped.iter().find(is_it)
            };
            let reason = left_out(&name).or_else(of_trait).or_else(|| left_out(owner?).filter(is_gone));
            tcx.dcx().err(match reason {
                Some(one) => {
                    format!("`{path}` of the crate `{}` is required, and cannot be there: {}", krate.name, one.reason)
                }
                None => format!("the crate `{}` has no `{path}`, which is required", krate.name),
            });
        }
    }

    /// Whether the type or function is there: `geom.flat.Point.new`.
    fn has(&self, name: &str) -> bool {
        self.types.iter().any(|(t, _)| t == name)
            || self.krate.functions.iter().any(|f| item_of(f).replace("::", ".") == name)
    }

    /// The crate and the path in it that the mark stands for. A method of a trait can be there under a name that Blood has
    /// given it, as `index_usize`, and under that of each form of its type.
    fn meant(&self, request: &Request, mark: &Mark) -> (usize, String) {
        let names = self.krate.offered.iter().filter(|(method, _)| *method == mark.item);
        let names: Vec<String> = names.map(|(_, name)| name.replace("::", ".")).collect();
        let name = names.iter().find(|name| self.has(name)).or(names.first());
        let parts = name.and_then(|name| name.split_once('.'));
        let found = parts.and_then(|(by, path)| {
            Some((request.crates.iter().position(|krate| krate.by == by)?, path.to_string()))
        });
        found.unwrap_or_else(|| (mark.crate_, mark.path.clone()))
    }

    /// Adds to `without` what leads to the culprits. If there is nothing left to add for any of them, returns one.
    pub fn rule_out(&self, culprits: Vec<Culprit>, without: &mut BTreeMap<String, String>) -> Option<Culprit> {
        let mut stuck = None;
        let count = without.len();
        for culprit in culprits {
            let mut items: BTreeSet<String> = culprit.wrappers.iter().flat_map(|symbol| self.items_of(symbol)).collect();
            if items.is_empty() {
                let types = self.types.iter().filter(|(_, hash)| culprit.types.contains(hash)).map(|(name, _)| name);
                let types: BTreeSet<_> = types.cloned().collect();
                let functions = self.krate.functions.iter().filter(|f| f.owner.as_ref().is_some_and(|of| types.contains(of)));
                items = functions.map(item_of).collect();
                if items.is_empty() {
                    items = types;
                }
            }
            // Everything here is in the library, so none of it was in `without` before.
            without.extend(items.into_iter().map(|item| (item, culprit.reason.to_string())));
            stuck = stuck.or(Some(culprit));
        }
        stuck.filter(|_| without.len() == count)
    }

    /// The functions and types that have this wrapper.
    fn items_of(&self, symbol: &str) -> Vec<String> {
        let has_helper = |f: &Function| f.helpers().iter().any(|helper| *helper == symbol);
        let functions = self.krate.functions.iter();
        let functions = functions.filter(|f| f.symbol == symbol || f.lent_symbol.as_deref() == Some(symbol) || has_helper(f));
        let types = self.krate.types.iter().filter_map(|shape| match shape {
            Shape::Object(object) if object.drop_symbol.as_deref() == Some(symbol) => Some(object.name.clone()),
            _ => None,
        });
        functions.map(item_of).chain(types).collect()
    }
}

/// As in [`Skipped::item`].
fn item_of(f: &Function) -> String {
    match &f.owner {
        Some(owner) => format!("{owner}::{}", f.name),
        None => f.name.clone(),
    }
}
