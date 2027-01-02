//! The `blood::` marks: what they expose, and which of them are mistakes.

mod picked;

pub use self::picked::{Picked, PickedType, With};

use crate::erased;
use crate::given;
use crate::kinds::{apart, exact::make as exact};
use rustc_ast::token::{Delimiter, LitKind, Token, TokenKind};
use rustc_ast::tokenstream::{TokenStream, TokenTree};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LocalDefId};
use rustc_hir::{AttrArgs, Attribute, HirId, Node, UseKind};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Ident, Span, Symbol};
use std::collections::BTreeSet;

pub struct Marked {
    pub types: Vec<ExposedType>,
    /// Those that have no size, and so no values. Their borrows and their box get a `pub type` each: see [`crate::given`].
    pub bare: Vec<ExposedType>,
    pub functions: Vec<ExposedFunction>,
    pub stand_ins: Vec<StandIn>,
    /// The functions that run a future to its end, and that let one go on by itself.
    pub block_on: Option<DefId>,
    /// The function that gets a thread ready for calls that are not `async`.
    pub enter: Option<DefId>,
    pub spawn: Option<DefId>,
    /// The types of Blood that have containers of their own, as their sizes: see [`exact`].
    pub exact: BTreeSet<usize>,
}

/// `blood::expose(as = Num) pub use serde_json::Number`: where data holds the type `item`, Blood has a `by`.
pub struct StandIn {
    /// The type, or the `pub type` that stands for one with its parameters.
    pub item: DefId,
    pub by: DefId,
    pub span: Span,
}

impl StandIn {
    /// The type of Rust that never comes to Blood itself.
    pub fn theirs<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Ty<'tcx> {
        tcx.erase_and_anonymize_regions(tcx.type_of(self.item).instantiate_identity())
    }
}

/// A free function, of this crate or of another one. A constant or a static is one for Blood, too.
pub struct ExposedFunction {
    pub with: Vec<With>,
    pub item: DefId,
    /// Its name in Blood.
    pub name: Symbol,
    /// Its name where it is exposed, which differs if the mark picks types for it more than once.
    pub exposed_as: Symbol,
    /// Where the consumer crate defines or re-exports it.
    pub span: Span,
}

/// What is in front of a type that has no size of its own, as a slice type of the crate: only these lead to one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pointer {
    Ref,
    Mut,
    Box,
}

pub struct ExposedType {
    /// The type whose methods it gets: the one behind the pointer, if there is one.
    pub item: DefId,
    /// Whether the `pub type` is for a borrow or a box of `item`, which has no size.
    pub pointer: Option<Pointer>,
    /// The `pub type` that gives a generic type its parameters, if there is one. A generic type with a mark of its own is that itself.
    pub alias: Option<DefId>,
    /// Its name in Blood.
    pub name: Symbol,
    /// Where the consumer crate defines or re-exports it.
    pub span: Span,
    pub methods: Methods,
    /// Whose methods it gets as well: `blood::expose(traits = [AsyncReadExt])`.
    pub traits: Vec<DefId>,
    /// The type parameters of the `pub type`: Blood gives them, see [`erased`].
    pub elements: Vec<Symbol>,
    pub with: Vec<With>,
    /// Whether it asks for `exact` types.
    pub is_exact: bool,
    /// Whether it is marked as `data`: it crosses by value, with every type that its fields reach.
    pub is_data: bool,
    /// Whether Blood has one owner of each value, though Rust may copy it.
    pub has_owner: bool,
    /// Whether the driver has made up the `pub type` and its name: see [`crate::given`].
    pub is_given: bool,
}

impl ExposedType {
    /// What the consumer crate calls it by.
    pub fn named(&self) -> DefId {
        self.alias.unwrap_or(self.item)
    }

    /// What `ty`, which is the type with any parameters, points to if there is a pointer, and `ty` otherwise.
    pub fn behind<'tcx>(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        match *ty.kind() {
            _ if self.pointer.is_none() => ty,
            ty::Ref(_, to, _) => to,
            ty::Adt(_, args) => args.type_at(0),
            _ => ty,
        }
    }

    /// The type, with the lifetimes of [`Self::named`] and a stand-in for each of its type parameters.
    pub fn ty<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Ty<'tcx> {
        self.sized(tcx, |_| erased::WORDS)
    }

    /// The same if the values of Blood for each type parameter have `size` words.
    pub fn sized<'tcx>(&self, tcx: TyCtxt<'tcx>, size: impl Fn(usize) -> usize) -> Ty<'tcx> {
        let ty = tcx.type_of(self.named());
        if self.elements.is_empty() {
            return ty.instantiate_identity();
        }
        let own = |p: &ty::GenericParamDef| tcx.mk_param_from_def(p);
        ty.instantiate(tcx, erased::arguments(tcx, self.named(), size, own))
    }
}

/// Which of the type's public methods Blood gets, of its own and of the traits that the mark names.
pub enum Methods {
    /// `blood::visible`: every method that is not marked `blood::skip`.
    All,
    /// `blood::expose`: every method that can cross.
    Possible,
    /// `blood::expose(methods = [..])`
    Listed(Vec<Ident>),
    /// `blood::expose(methods = [.., first])`: every method that can cross, and these, which it would leave out or only note.
    Beside(Vec<Ident>),
    /// The type itself has no mark: a type marked as `data` holds it.
    None,
}

impl Methods {
    /// Where the mark names the method, if it does.
    pub fn named(&self, name: &str) -> Option<Ident> {
        self.names().iter().find(|n| n.name.as_str() == name).copied()
    }

    /// The methods that the mark names.
    pub fn names(&self) -> &[Ident] {
        match self {
            Methods::Listed(names) | Methods::Beside(names) => names,
            Methods::All | Methods::Possible | Methods::None => &[],
        }
    }
}

/// What stands in the parentheses of a mark.
#[derive(Default)]
struct Arguments {
    is_data: bool,
    has_owner: bool,
    methods: Option<Methods>,
    traits: Option<Vec<Ident>>,
    stand_in: Option<Ident>,
    exact: Option<Vec<Ident>>,
    with: Vec<With>,
    /// The name in Blood of a type that the driver has made up.
    given: Option<Symbol>,
}

impl Arguments {
    /// Whether they are some of those that `blood::visible` takes.
    fn is_for_visible(&self) -> bool {
        let Arguments { is_data, has_owner, methods, traits, stand_in, exact, with, given } = self;
        let is_empty = methods.is_none() && traits.is_none() && stand_in.is_none() && exact.is_none() && given.is_none();
        is_empty && (*is_data || *has_owner || !with.is_empty())
    }
}

/// Finds the marked items. Marks that make no sense are reported as compile errors.
pub fn collect(tcx: TyCtxt<'_>) -> Marked {
    check(tcx);
    let mut marked = Marked {
        types: Vec::new(),
        bare: Vec::new(),
        functions: Vec::new(),
        stand_ins: Vec::new(),
        block_on: None,
        enter: None,
        spawn: None,
        exact: BTreeSet::new(),
    };
    // The driver's own traits, each for the type with the name.
    let mut ways = Vec::new();
    for local in tcx.hir_crate_items(()).definitions() {
        let item = local.to_def_id();
        match tcx.def_kind(item) {
            DefKind::Struct | DefKind::Enum | DefKind::Union if is_marked(tcx, item, "visible") => {
                let (name, span) = (tcx.item_name(item), tcx.def_span(item));
                let is_given = given::is_given(tcx, item);
                let (name, methods) =
                    if is_given { (given::name_of(name), Methods::Possible) } else { (name, Methods::All) };
                let Arguments { is_data, has_owner, with, .. } = visible(tcx, local);
                let parameters = &tcx.generics_of(item).own_params;
                if parameters.iter().any(|p| matches!(p.kind, ty::GenericParamDefKind::Const { .. })) {
                    let message = format!(
                        "`{name}` has a constant as a parameter: remove the mark, and give it a number in a `#[blood::expose] pub type`"
                    );
                    tcx.dcx().span_err(span, message);
                    continue;
                }
                let types = parameters.iter().filter(|p| matches!(p.kind, ty::GenericParamDefKind::Type { .. }));
                let elements: Vec<_> = types.map(|p| p.name).collect();
                marked.types.push(ExposedType {
                    item,
                    pointer: None,
                    // By itself it names what `pub type Queue<T> = Queue<T>` would.
                    alias: (!elements.is_empty()).then_some(item),
                    name,
                    span,
                    methods,
                    traits: Vec::new(),
                    elements,
                    with,
                    is_exact: false,
                    is_data,
                    has_owner,
                    is_given,
                });
            }
            DefKind::Trait => ways.extend(given::ways_of(tcx, item).map(|name| (name, item))),
            DefKind::Fn | DefKind::Const | DefKind::Static { .. } if is_marked(tcx, item, "visible") => {
                let (name, span) = (tcx.item_name(item), tcx.def_span(item));
                marked.functions.extend(one_for_each(item, name, span, visible(tcx, local).with));
            }
            DefKind::Fn if is_marked(tcx, item, "block_on") => {
                only(tcx, &mut marked.block_on, item, "block_on")
            }
            DefKind::Fn if is_marked(tcx, item, "enter") => only(tcx, &mut marked.enter, item, "enter"),
            DefKind::Fn if is_marked(tcx, item, "spawn") => only(tcx, &mut marked.spawn, item, "spawn"),
            DefKind::Use => re_exported(tcx, local, &mut marked),
            DefKind::TyAlias => {
                let (exact, ty) = with_parameters(tcx, local, &mut marked.stand_ins).unzip();
                marked.exact.extend(exact.into_iter().flatten());
                let has_size = is_sized(tcx, item, tcx.type_of(item).instantiate_identity());
                if has_size { &mut marked.types } else { &mut marked.bare }.extend(ty);
            }
            _ => {}
        }
    }
    for (name, of) in ways {
        marked.types.iter_mut().filter(|t| t.name == name).for_each(|t| t.traits.push(of));
    }
    marked
}

/// A crate has one runtime.
fn only(tcx: TyCtxt<'_>, place: &mut Option<DefId>, item: DefId, mark: &str) {
    if let Some(first) = place.replace(item) {
        let message = format!("`blood::{mark}` marks `{}` already", tcx.def_path_str(first));
        tcx.dcx().span_err(tcx.def_span(item), message);
    }
}

fn marks<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, mark: &str) -> Vec<&'tcx Attribute> {
    tcx.get_attrs_by_path(item, &[Symbol::intern("blood"), Symbol::intern(mark)]).collect()
}

pub fn is_marked(tcx: TyCtxt<'_>, item: DefId, mark: &str) -> bool {
    !marks(tcx, item, mark).is_empty()
}

/// Whether the method belongs to a type that is marked `blood::visible`.
fn is_exposed_method(tcx: TyCtxt<'_>, method: DefId) -> bool {
    let of_visible_type = |i| {
        let adt = tcx.type_of(i).instantiate_identity().ty_adt_def();
        adt.is_some_and(|adt| is_marked(tcx, adt.did(), "visible"))
    };
    tcx.visibility(method).is_public() && tcx.inherent_impl_of_assoc(method).is_some_and(of_visible_type)
}

/// rustc accepts any `blood::` attribute anywhere. One that would have no effect is an error.
fn check(tcx: TyCtxt<'_>) {
    for owner in tcx.hir_crate_items(()).owners() {
        for (node, attributes) in tcx.hir_attr_map(owner).map.iter() {
            let kind = (node.as_u32() == 0).then(|| tcx.def_kind(owner));
            // The constructor of `struct S(..)` repeats the attributes of `S`.
            if let Node::Ctor(_) = tcx.hir_node(HirId { owner, local_id: *node }) {
                continue;
            }
            for attribute in
                attributes.iter().filter(|a| !a.is_parsed_attr() && a.path()[0].as_str() == "blood")
            {
                let name = attribute.path().iter().map(|s| s.as_str()).collect::<Vec<_>>().join("::");
                let problem = match name.as_str() {
                    "blood::skip" | "blood::block_on" | "blood::spawn" | "blood::enter"
                    | "blood::keeps_any"
                        if !attribute.is_word() =>
                    {
                        "takes no arguments"
                    }
                    "blood::tells_types" => match kind {
                        Some(DefKind::Mod) if owner.def_id == CRATE_DEF_ID && apart::number(attribute).is_some() => continue,
                        Some(DefKind::Mod) if owner.def_id == CRATE_DEF_ID => "takes how many types, from 2 to 200: `blood::tells_types(16)`",
                        _ => "belongs on the crate: `#![cfg_attr(blood, blood::tells_types(16))]` at its top",
                    },
                    "blood::visible" if !attribute.is_word() => match (kind, arguments(attribute)) {
                        (Some(DefKind::Struct | DefKind::Enum | DefKind::Union), Some(said)) if said.is_for_visible() => continue,
                        (Some(DefKind::Fn), Some(said)) if said.is_for_visible() && !said.is_data && !said.has_owner => continue,
                        _ => {
                            "takes no arguments, except `data` or `one_owner` on a struct or an enum, and on these and on a free function the types \
                             that a function has for its parameters, `with = [method(T = Type)]`"
                        }
                    },
                    "blood::visible" => match kind {
                        Some(DefKind::Struct | DefKind::Enum | DefKind::Union | DefKind::Fn | DefKind::Trait | DefKind::Const | DefKind::Static { .. }) => continue,
                        _ => "belongs on a struct, an enum, a union or a free function, or on a trait, a constant or a static",
                    },
                    "blood::block_on" | "blood::spawn" => match kind {
                        Some(DefKind::Fn) => continue,
                        _ => "belongs on the free function that hands a future to your runtime",
                    },
                    "blood::enter" => match kind {
                        Some(DefKind::Fn) => continue,
                        _ => "belongs on the free function that gets a thread ready for your runtime",
                    },
                    "blood::keeps_any" => match kind {
                        Some(DefKind::Mod) if owner.def_id == CRATE_DEF_ID => continue,
                        _ => "belongs on the crate: `#![cfg_attr(blood, blood::keeps_any)]` at its top",
                    },
                    "blood::expose" => match kind {
                        Some(DefKind::Use | DefKind::TyAlias) => continue,
                        _ => {
                            "belongs on the `pub use` of a type, a trait, a function or a constant from another crate, or on a `pub type` for a \
                             generic type with its parameters"
                        }
                    },
                    "blood::skip" => match kind {
                        Some(DefKind::AssocFn | DefKind::AssocConst) if is_exposed_method(tcx, owner.to_def_id()) => continue,
                        _ => {
                            "does nothing here: it belongs on a public method or constant in an `impl` of a visible type"
                        }
                    },
                    _ => {
                        "is not a mark that Blood knows: use `blood::visible`, `blood::expose` or `blood::skip`, and \
                         `blood::block_on`, `blood::spawn` or `blood::enter` for futures"
                    }
                };
                tcx.dcx().span_err(attribute.span(), format!("`{name}` {problem}"));
            }
        }
    }
}

/// The function that is exposed as `name`: one for each time that the mark picks types for it.
fn one_for_each(item: DefId, name: Symbol, span: Span, with: Vec<With>) -> Vec<ExposedFunction> {
    let of = |name_in_blood, with| ExposedFunction { item, name: name_in_blood, exposed_as: name, with, span };
    if with.len() < 2 {
        return vec![of(name, with)];
    }
    with.iter().map(|one| of(one.name_among(with.iter()), vec![one.clone()])).collect()
}

/// What the marks `blood::visible` of an item say.
fn visible(tcx: TyCtxt<'_>, item: LocalDefId) -> Arguments {
    // One that says anything else is an error by now.
    let mut said = marks(tcx, item.to_def_id(), "visible").into_iter().filter_map(arguments);
    let Some(mut first) = said.next() else { return Arguments::default() };
    if let Err((span, why)) = picked::resolve(tcx, item, &mut first.with) {
        tcx.dcx().span_err(span, why);
        first.with.clear();
    }
    first
}

/// Adds the type or function that a `use` marked `blood::expose` names.
fn re_exported(tcx: TyCtxt<'_>, item: LocalDefId, marked: &mut Marked) {
    let Some((mark, Arguments { is_data, has_owner, methods, traits, stand_in, exact, with, given: _ })) =
        expose(tcx, item)
    else {
        return;
    };
    let error = |span, message: &str| {
        tcx.dcx().span_err(span, message.to_string());
    };
    if exact.is_some() {
        return error(mark, NOT_FOR_ANY);
    }
    let (path, kind) = tcx.hir_expect_item(item).expect_use();
    let UseKind::Single(name) = kind else {
        return error(mark, "`blood::expose` takes one item at a time: give each its own `pub use`");
    };
    let span = tcx.def_span(item);
    let def = match path.res.type_ns {
        Some(Res::Def(DefKind::Struct | DefKind::Enum | DefKind::Union, def)) if def.is_local() => {
            let message =
                format!("`{name}` is a type of this crate: mark its definition `#[blood::visible]`");
            return error(span, &message);
        }
        Some(Res::Def(DefKind::Struct | DefKind::Enum | DefKind::Union, def)) => def,
        Some(Res::Def(DefKind::Trait, def)) if def.is_local() => {
            return error(span, &format!("`{name}` is a trait of this crate: mark its definition `#[blood::visible]`"));
        }
        // `own_trait` finds it by itself.
        Some(Res::Def(DefKind::Trait, _)) => {
            if is_data || has_owner || methods.is_some() || traits.is_some() || stand_in.is_some() || !with.is_empty() {
                error(mark, "`blood::expose` takes no arguments on a trait");
            }
            return;
        }
        _ => {
            match path.res.value_ns {
                Some(Res::Def(DefKind::Fn, def)) if def.is_local() => error(
                    span,
                    &format!("`{name}` is a function of this crate: mark its definition `#[blood::visible]`"),
                ),
                Some(Res::Def(DefKind::Const | DefKind::Static { .. }, def)) if def.is_local() => error(
                    span,
                    &format!("`{name}` is a constant or a static of this crate: mark its definition `#[blood::visible]`"),
                ),
                Some(Res::Def(DefKind::Const | DefKind::Static { .. }, _))
                    if is_data || has_owner || methods.is_some() || traits.is_some() || stand_in.is_some() || !with.is_empty() =>
                {
                    error(mark, "`blood::expose` takes no arguments on a constant or a static")
                }
                Some(Res::Def(DefKind::Const | DefKind::Static { .. }, item)) => {
                    marked.functions.extend(one_for_each(item, name.name, span, with))
                }
                Some(Res::Def(DefKind::Fn, _)) if methods.is_some() || traits.is_some() => {
                    error(span, &format!("`{name}` is a function, which has no methods"))
                }
                Some(Res::Def(DefKind::Fn, _)) if has_owner => error(span, &format!("`{name}` is a function, and only a value has an owner")),
                Some(Res::Def(DefKind::Fn, _)) if is_data || stand_in.is_some() => {
                    error(span, &format!("`{name}` is a function, and only a type can cross as data"))
                }
                Some(Res::Def(DefKind::Fn, item)) => {
                    marked.functions.extend(one_for_each(item, name.name, span, with))
                }
                _ => error(
                    span,
                    &format!(
                        "`{name}` is no struct, enum or function, nor a trait, a constant or a static, and `blood::expose` takes nothing else"
                    ),
                ),
            }
            return;
        }
    };
    let Some(stand_in) = stand_in else {
        let methods = methods.unwrap_or(Methods::Possible);
        return marked.types.push(ExposedType {
            item: def,
            pointer: None,
            alias: None,
            name: name.name,
            span,
            methods,
            traits: named_traits(tcx, item, traits),
            elements: Vec::new(),
            with,
            is_exact: false,
            is_data,
            has_owner,
            is_given: false,
        });
    };
    marked.stand_ins.extend(crossing_as(tcx, item, def, stand_in));
}

/// The mark of `local` that says that the type `item` crosses as `name`.
fn crossing_as(tcx: TyCtxt<'_>, local: LocalDefId, item: DefId, name: Ident) -> Option<StandIn> {
    let by = in_module(tcx, local, name, |kind| matches!(kind, DefKind::Struct | DefKind::Enum));
    if by.is_none() {
        let message = format!("there is no struct or enum `{name}` in this module");
        tcx.dcx().span_err(name.span, message);
    }
    Some(StandIn { item, by: by?, span: tcx.def_span(local) })
}

/// What `name` is in the module in which `item` stands, among the items of some kinds.
fn in_module(
    tcx: TyCtxt<'_>,
    item: LocalDefId,
    name: Ident,
    is_kind: impl Fn(DefKind) -> bool,
) -> Option<DefId> {
    let module = tcx.parent_module_from_def_id(item).to_local_def_id();
    tcx.module_children_local(module).iter().find_map(|child| match child.res {
        Res::Def(kind, found) if is_kind(kind) && child.ident.name == name.name => Some(found),
        _ => None,
    })
}

/// The traits that the mark of `item` lists.
fn named_traits(tcx: TyCtxt<'_>, item: LocalDefId, names: Option<Vec<Ident>>) -> Vec<DefId> {
    let error = |name: Ident, message: String| {
        tcx.dcx().span_err(name.span, message);
        None
    };
    let find = |name: Ident| {
        let Some(found) = in_module(tcx, item, name, |kind| kind == DefKind::Trait) else {
            let message = format!(
                "there is no trait `{name}` in this module: bring it in with `pub use`, so that the wrappers can name it"
            );
            return error(name, message);
        };
        Some(found)
    };
    names.into_iter().flatten().filter_map(find).collect()
}

const NOT_FOR_ANY: &str = "`exact` belongs on a `pub type` with a type parameter that Blood gives";

/// Whether the `alias` has fewer lifetimes than the type that it gives `args` to: one of these is `'static` then, or stands there
/// twice, and an `impl` may hold for just that.
fn fixes_lifetimes(tcx: TyCtxt<'_>, alias: DefId, args: ty::GenericArgsRef<'_>) -> bool {
    args.regions().count() > tcx.generics_of(alias).own_params.len()
}

/// The type that a `type` marked `blood::expose` stands for, and what its mark says about exact types.
/// One that crosses as another type goes to `stand_ins` instead.
fn with_parameters(
    tcx: TyCtxt<'_>,
    local: LocalDefId,
    stand_ins: &mut Vec<StandIn>,
) -> Option<(Vec<usize>, ExposedType)> {
    let (mark, Arguments { is_data, has_owner, methods, traits, stand_in, exact, with, given }) = expose(tcx, local)?;
    let (alias, span) = (local.to_def_id(), tcx.def_span(local));
    let (name, is_given) = (given.unwrap_or(tcx.item_name(alias)), given.is_some());
    let ty = tcx.type_of(alias).instantiate_identity();
    let pointer = pointer(tcx, alias, ty);
    let problem = match pointer.map_or(ty, |(_, to)| to).kind() {
        ty::Adt(adt, _)
            if stand_in.is_some()
                && pointer.is_none()
                && !adt.did().is_local()
                && tcx.generics_of(alias).is_empty() =>
        {
            stand_ins.extend(crossing_as(tcx, local, alias, stand_in?));
            return None;
        }
        _ if stand_in.is_some() => {
            "cannot cross as another type: only a type of another crate with all its parameters can"
        }
        _ if (tcx.generics_of(alias).own_params.iter())
            .any(|p| matches!(p.kind, ty::GenericParamDefKind::Const { .. })) =>
        {
            "has a constant as a parameter: give it a number"
        }
        ty::Adt(adt, args)
            if adt.did().is_local()
                && args.non_erasable_generics().next().is_none()
                && !fixes_lifetimes(tcx, alias, args) =>
        {
            "stands for a type of this crate that is not generic: mark its definition `#[blood::visible]`"
        }
        ty::Adt(..)
            if pointer.is_none()
                && !is_sized(tcx, alias, ty)
                && (is_data || has_owner || methods.is_some() || traits.is_some() || exact.is_some() || !with.is_empty()) =>
        {
            "has no size, and its borrows and its box have different methods: give each that needs more than `blood::expose` a `pub type` of its own, as `&'a` of it"
        }
        ty::Adt(adt, _) => {
            let parameters = tcx.generics_of(alias).own_params.iter();
            let types = parameters.filter(|p| matches!(p.kind, ty::GenericParamDefKind::Type { .. }));
            let elements: Vec<_> = types.map(|p| p.name).collect();
            if exact.is_some() && elements.is_empty() {
                tcx.dcx().span_err(mark, NOT_FOR_ANY);
            }
            let is_exact = exact.is_some();
            let sizes = exact.into_iter().flatten().filter_map(|name| {
                let size = exact::size(name.as_str());
                if size.is_none() {
                    let message = format!("`{name}` cannot be `exact`: only whole numbers like `u64` can");
                    tcx.dcx().span_err(name.span, message);
                }
                size
            });
            let sizes = sizes.collect();
            let methods = methods.unwrap_or(Methods::Possible);
            let item = adt.did();
            let traits = named_traits(tcx, local, traits);
            let ty = ExposedType {
                item,
                pointer: pointer.map(|(pointer, _)| pointer),
                alias: Some(alias),
                name,
                span,
                methods,
                traits,
                elements,
                with,
                is_exact,
                is_data,
                has_owner,
                is_given,
            };
            return Some((sizes, ty));
        }
        _ => {
            "is no struct, enum or union, nor a borrow of one without a size, and `blood::expose` takes nothing else"
        }
    };
    tcx.dcx().span_err(span, format!("`{name}` {problem}"));
    None
}

/// The type without a size that `ty` leads to, and how.
pub fn pointer<'tcx>(tcx: TyCtxt<'tcx>, alias: DefId, ty: Ty<'tcx>) -> Option<(Pointer, Ty<'tcx>)> {
    let (pointer, to) = match *ty.kind() {
        ty::Ref(_, to, mutability) => (if mutability.is_mut() { Pointer::Mut } else { Pointer::Ref }, to),
        ty::Adt(adt, args) if adt.is_box() => (Pointer::Box, args.type_at(0)),
        _ => return None,
    };
    (to.is_adt() && !is_sized(tcx, alias, to)).then_some((pointer, to))
}

/// Whether the type that the `pub type` is for, or that it leads to, has a size.
fn is_sized<'tcx>(tcx: TyCtxt<'tcx>, alias: DefId, ty: Ty<'tcx>) -> bool {
    ty.is_sized(tcx, ty::TypingEnv::non_body_analysis(tcx, alias))
}

/// Where the mark `blood::expose` of the item stands, if it has one, and what it says.
fn expose(tcx: TyCtxt<'_>, item: LocalDefId) -> Option<(Span, Arguments)> {
    let marks = marks(tcx, item.to_def_id(), "expose");
    let mark = marks.first()?;
    let error = |span, message: &str| {
        tcx.dcx().span_err(span, message.to_string());
        None
    };
    if let Some(second) = marks.get(1) {
        return error(second.span(), "`blood::expose` stands here twice");
    }
    let is_ours = given::is_given(tcx, item.to_def_id());
    let Some(mut arguments) = arguments(mark).filter(|arguments| arguments.given.is_none() || is_ours) else {
        return error(
            mark.span(),
            "`blood::expose` takes nothing, `data`, `one_owner`, the methods to expose, `methods = [first, second]`, the traits \
             whose methods it gets as well, `traits = [First]`, the numbers that a generic type is compiled for, `exact = [u64]`, the types that a method has for its parameters, `with = [method(T = Type)]`, or the type that Blood gets instead, `as = Type`",
        );
    };
    let lists = [&arguments.traits, &arguments.exact].into_iter().flatten().map(|names| &names[..]);
    for names in lists.chain(arguments.methods.as_ref().map(Methods::names)) {
        let mut all = names.iter().enumerate();
        if let Some((_, second)) = all.find(|(i, n)| names[..*i].iter().any(|m| m.name == n.name)) {
            return error(second.span, &format!("`{second}` is listed twice"));
        }
    }
    if arguments.stand_in.is_some()
        && (arguments.is_data
            || arguments.has_owner
            || arguments.methods.is_some()
            || arguments.traits.is_some()
            || !arguments.with.is_empty())
    {
        return error(mark.span(), "`as` stands alone: the type itself does not cross");
    }
    if let Err((span, why)) = picked::resolve(tcx, item, &mut arguments.with) {
        return error(span, &why);
    }
    Some((mark.span(), arguments))
}

/// The arguments of a mark, or `None` if they are anything but some of `data`, `one_owner`, `methods = [first, second]`, which may begin with `..`,
/// `traits = [First]`, `exact = [first, second]` and `as = Type`, each at most once and with commas in between.
fn arguments(mark: &Attribute) -> Option<Arguments> {
    let mut found = Arguments::default();
    let AttrArgs::Delimited(arguments) = &mark.get_normal_item().args else {
        return mark.is_word().then_some(found);
    };
    for argument in parts(&arguments.tokens) {
        let [TokenTree::Token(key, _), value @ ..] = &argument[..] else { return None };
        match (key.ident()?.0.as_str(), value) {
            ("data", []) if !found.is_data => found.is_data = true,
            ("one_owner", []) if !found.has_owner => found.has_owner = true,
            (
                key @ ("methods" | "traits" | "exact"),
                [
                    TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _),
                    TokenTree::Delimited(_, _, Delimiter::Bracket, list),
                ],
            ) => {
                let mut names = Vec::new();
                let mut list: Vec<_> = list.iter().collect();
                let has_rest = key == "methods" && matches!(list.first(), Some(TokenTree::Token(Token { kind: TokenKind::DotDot, .. }, _)));
                if has_rest {
                    // With the comma.
                    list.drain(..list.len().min(2));
                }
                for (i, token) in list.into_iter().enumerate() {
                    match token {
                        TokenTree::Token(name, _) if i % 2 == 0 => names.push(name.ident()?.0),
                        TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _) => {}
                        _ => return None,
                    }
                }
                let is_second = match key {
                    "exact" => found.exact.replace(names).is_some(),
                    "traits" => found.traits.replace(names).is_some(),
                    _ => found.methods.replace(if has_rest { Methods::Beside(names) } else { Methods::Listed(names) }).is_some(),
                };
                if is_second {
                    return None;
                }
            }
            (
                "with",
                [
                    TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _),
                    TokenTree::Delimited(_, _, Delimiter::Bracket, list),
                ],
            ) if found.with.is_empty() => {
                found.with = picked::read(&parts(list))?;
            }
            ("as", [TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _), TokenTree::Token(name, _)])
                if found.stand_in.is_none() =>
            {
                found.stand_in = Some(name.ident()?.0);
            }
            // Only in the module of the driver's own: see `expose`.
            (
                "given",
                [TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _), TokenTree::Token(name, _)],
            ) if found.given.is_none() => {
                let TokenKind::Literal(name) = name.kind else { return None };
                found.given = (name.kind == LitKind::Str).then_some(name.symbol);
                found.given?;
            }
            _ => return None,
        }
    }
    Some(found)
}

/// What stands between the commas. One after the last is as good as none.
fn parts(tokens: &TokenStream) -> Vec<Vec<&TokenTree>> {
    let is_comma = |t: &&TokenTree| matches!(t, TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _));
    let tokens: Vec<&TokenTree> = tokens.iter().collect();
    let tokens = match &tokens[..] {
        [rest @ .., last] if is_comma(last) => rest,
        all => all,
    };
    tokens.split(is_comma).map(<[_]>::to_vec).collect()
}
