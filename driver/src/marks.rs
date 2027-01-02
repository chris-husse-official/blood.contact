//! The `blood::` marks: what they expose, and which of them are mistakes.

use crate::erased;
use crate::kinds::exact::make as exact;
use rustc_ast::token::{Delimiter, LitKind, Token, TokenKind};
use rustc_ast::tokenstream::{TokenStream, TokenTree};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LocalDefId};
use rustc_hir::{AttrArgs, Attribute, HirId, Node, UseKind};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Ident, Span, Symbol, kw};
use std::collections::BTreeSet;
use std::fmt;

pub struct Marked {
    pub types: Vec<ExposedType>,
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

/// A free function, of this crate or of another one.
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
    /// The `pub type` that gives a generic type its parameters, if there is one.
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
    /// The type itself has no mark: a type marked as `data` holds it.
    None,
}

/// What stands in the parentheses of a mark.
#[derive(Default)]
struct Arguments {
    is_data: bool,
    methods: Option<Vec<Ident>>,
    traits: Option<Vec<Ident>>,
    stand_in: Option<Ident>,
    exact: Option<Vec<Ident>>,
    with: Vec<With>,
}

/// The types that a mark picks for one method: `layer(L = Retry)`.
#[derive(Clone)]
pub struct With {
    pub method: Ident,
    /// What is picked for each type parameter, or for the argument whose type is one.
    pub types: Vec<(Ident, Picked)>,
}

#[derive(Clone)]
pub struct Picked {
    pub by: Option<ty::Mutability>,
    /// The type, or that of the elements for `&[u8]`. `_` is what Blood gets without a mark.
    pub name: Ident,
    pub is_slice: bool,
    /// None for a type of the language, as `u64`, for `String`, and for a number.
    pub item: Option<DefId>,
}

impl Picked {
    /// The value of a `const` parameter.
    pub fn number(&self) -> Option<u64> {
        self.name.as_str().parse().ok()
    }

    pub fn is_any(&self) -> bool {
        self.name.name == kw::Underscore
    }
}

impl With {
    /// The type that is picked last.
    pub fn last(&self) -> Symbol {
        self.types.last().expect("a mark without a type is none").1.name.name
    }

    /// What the method is called if there is more than one of it: `layer_retry`.
    pub fn name(&self) -> Symbol {
        if self.last() == kw::Underscore {
            return self.method.name;
        }
        let mut name = format!("{}_", self.method);
        for (i, c) in self.last().as_str().char_indices() {
            if i > 0 && c.is_uppercase() {
                name.push('_');
            }
            name.extend(c.to_lowercase());
        }
        Symbol::intern(&name)
    }
}

impl fmt::Display for Picked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let by = match self.by {
            Some(mutability) if mutability.is_mut() => "&mut ",
            Some(_) => "&",
            None => "",
        };
        match self.is_slice {
            true => write!(f, "{by}[{}]", self.name),
            false => write!(f, "{by}{}", self.name),
        }
    }
}

/// Finds the marked items. Marks that make no sense are reported as compile errors.
pub fn collect(tcx: TyCtxt<'_>) -> Marked {
    check(tcx);
    let mut marked = Marked {
        types: Vec::new(),
        functions: Vec::new(),
        stand_ins: Vec::new(),
        block_on: None,
        enter: None,
        spawn: None,
        exact: BTreeSet::new(),
    };
    for local in tcx.hir_crate_items(()).definitions() {
        let item = local.to_def_id();
        match tcx.def_kind(item) {
            DefKind::Struct | DefKind::Enum if is_marked(tcx, item, "visible") => {
                let (name, span) = (tcx.item_name(item), tcx.def_span(item));
                let is_data = marks(tcx, item, "visible").iter().any(|mark| !mark.is_word());
                marked.types.push(ExposedType {
                    item,
                    pointer: None,
                    alias: None,
                    name,
                    span,
                    methods: Methods::All,
                    traits: Vec::new(),
                    elements: Vec::new(),
                    with: Vec::new(),
                    is_exact: false,
                    is_data,
                });
            }
            DefKind::Fn if is_marked(tcx, item, "visible") => {
                let (name, span) = (tcx.item_name(item), tcx.def_span(item));
                marked.functions.push(ExposedFunction { item, name, exposed_as: name, with: Vec::new(), span });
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
                marked.types.extend(ty);
            }
            _ => {}
        }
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
                    "blood::skip" | "blood::block_on" | "blood::spawn" | "blood::enter" | "blood::keeps_any"
                        if !attribute.is_word() =>
                    {
                        "takes no arguments"
                    }
                    "blood::visible" if !attribute.is_word() => match (kind, arguments(attribute)) {
                        (
                            Some(DefKind::Struct | DefKind::Enum),
                            Some(Arguments {
                                is_data: true,
                                methods: None,
                                traits: None,
                                stand_in: None,
                                exact: None,
                                with,
                            }),
                        ) if with.is_empty() => continue,
                        _ => "takes no arguments, except `data` on a struct or an enum",
                    },
                    "blood::visible" => match kind {
                        Some(DefKind::Struct | DefKind::Enum | DefKind::Fn) => continue,
                        _ => "belongs on a struct, an enum or a free function",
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
                            "belongs on the `pub use` of a type or function from another crate, or on a `pub type` for a \
                             generic type with its parameters"
                        }
                    },
                    "blood::skip" => match kind {
                        Some(DefKind::AssocFn) if is_exposed_method(tcx, owner.to_def_id()) => continue,
                        _ => {
                            "does nothing here: it belongs on a public method in an `impl` of a visible type"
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

/// Adds the type or function that a `use` marked `blood::expose` names.
fn re_exported(tcx: TyCtxt<'_>, item: LocalDefId, marked: &mut Marked) {
    let Some((mark, Arguments { is_data, methods, traits, stand_in, exact, with })) = expose(tcx, item) else {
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
        Some(Res::Def(DefKind::Struct | DefKind::Enum, def)) if def.is_local() => {
            let message =
                format!("`{name}` is a type of this crate: mark its definition `#[blood::visible]`");
            return error(span, &message);
        }
        Some(Res::Def(DefKind::Struct | DefKind::Enum, def)) => def,
        _ => {
            match path.res.value_ns {
                Some(Res::Def(DefKind::Fn, def)) if def.is_local() => error(
                    span,
                    &format!("`{name}` is a function of this crate: mark its definition `#[blood::visible]`"),
                ),
                Some(Res::Def(DefKind::Fn, _)) if methods.is_some() || traits.is_some() => {
                    error(span, &format!("`{name}` is a function, which has no methods"))
                }
                Some(Res::Def(DefKind::Fn, _)) if is_data || stand_in.is_some() => {
                    error(span, &format!("`{name}` is a function, and only a type can cross as data"))
                }
                Some(Res::Def(DefKind::Fn, item)) => {
                    // One for each that the mark picks types for.
                    let is_one = with.len() < 2;
                    let add = |with: Vec<With>| {
                        let name_of = |with: &With| if is_one { name.name } else { with.name() };
                        let of_mark = with.first().map_or(name.name, name_of);
                        ExposedFunction { item, name: of_mark, exposed_as: name.name, with, span }
                    };
                    match is_one {
                        true => marked.functions.push(add(with)),
                        false => marked.functions.extend(with.into_iter().map(|one| add(vec![one]))),
                    }
                }
                _ => error(
                    span,
                    &format!(
                        "`{name}` is no struct, enum or function, and `blood::expose` takes nothing else"
                    ),
                ),
            }
            return;
        }
    };
    let Some(stand_in) = stand_in else {
        let methods = methods.map_or(Methods::Possible, Methods::Listed);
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

/// The type that a `type` marked `blood::expose` stands for, and what its mark says about exact types.
/// One that crosses as another type goes to `stand_ins` instead.
fn with_parameters(
    tcx: TyCtxt<'_>,
    local: LocalDefId,
    stand_ins: &mut Vec<StandIn>,
) -> Option<(Vec<usize>, ExposedType)> {
    let (mark, Arguments { is_data, methods, traits, stand_in, exact, with }) = expose(tcx, local)?;
    let (alias, name, span) = (local.to_def_id(), tcx.item_name(local.to_def_id()), tcx.def_span(local));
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
        ty::Adt(adt, args) if adt.did().is_local() && args.non_erasable_generics().next().is_none() => {
            "stands for a type of this crate that is not generic: mark its definition `#[blood::visible]`"
        }
        ty::Adt(adt, _) if !adt.is_union() => {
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
            let methods = methods.map_or(Methods::Possible, Methods::Listed);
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
            };
            return Some((sizes, ty));
        }
        _ => "is no struct or enum, nor a borrow of one without a size, and `blood::expose` takes nothing else",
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
    let is_sized = to.is_sized(tcx, ty::TypingEnv::non_body_analysis(tcx, alias));
    (to.is_adt() && !is_sized).then_some((pointer, to))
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
    let Some(mut arguments) = arguments(mark) else {
        return error(
            mark.span(),
            "`blood::expose` takes nothing, `data`, the methods to expose, `methods = [first, second]`, the traits \
             whose methods it gets as well, `traits = [First]`, the numbers that a generic type is compiled for, `exact = [u64]`, the types that a method has for its parameters, `with = [method(T = Type)]`, or the type that Blood gets instead, `as = Type`",
        );
    };
    for names in [&arguments.methods, &arguments.traits, &arguments.exact].into_iter().flatten() {
        let mut all = names.iter().enumerate();
        if let Some((_, second)) = all.find(|(i, n)| names[..*i].iter().any(|m| m.name == n.name)) {
            return error(second.span, &format!("`{second}` is listed twice"));
        }
    }
    if arguments.stand_in.is_some()
        && (arguments.is_data
            || arguments.methods.is_some()
            || arguments.traits.is_some()
            || !arguments.with.is_empty())
    {
        return error(mark.span(), "`as` stands alone: the type itself does not cross");
    }
    for (_, picked) in arguments.with.iter_mut().flat_map(|with| &mut with.types) {
        if erased::simple(tcx, picked.name.name).is_some() || picked.number().is_some() || picked.is_any() {
            continue;
        }
        let is_type = |kind| matches!(kind, DefKind::Struct | DefKind::Enum | DefKind::TyAlias);
        if picked.is_slice {
            return error(picked.name.span, "a slice in `with` is one of numbers or of texts, as `&[u8]`");
        }
        picked.item = in_module(tcx, item, picked.name, is_type);
        if picked.item.is_none() {
            return error(picked.name.span, &format!("there is no type `{}` in this module", picked.name));
        }
    }
    Some((mark.span(), arguments))
}

/// The arguments of a mark, or `None` if they are anything but some of `data`, `methods = [first, second]`,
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
            (
                key @ ("methods" | "traits" | "exact"),
                [
                    TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _),
                    TokenTree::Delimited(_, _, Delimiter::Bracket, list),
                ],
            ) => {
                let mut names = Vec::new();
                for (i, token) in list.iter().enumerate() {
                    match token {
                        TokenTree::Token(name, _) if i % 2 == 0 => names.push(name.ident()?.0),
                        TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _) => {}
                        _ => return None,
                    }
                }
                let place = match key {
                    "exact" => &mut found.exact,
                    "traits" => &mut found.traits,
                    _ => &mut found.methods,
                };
                if place.replace(names).is_some() {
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
                found.with = parts(list).iter().map(|one| with(one)).collect::<Option<_>>()?;
            }
            ("as", [TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _), TokenTree::Token(name, _)])
                if found.stand_in.is_none() =>
            {
                found.stand_in = Some(name.ident()?.0);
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

/// One element of `with = [..]`: `method(T = Type, argument = &mut Other)`.
fn with(tokens: &[&TokenTree]) -> Option<With> {
    let [TokenTree::Token(method, _), TokenTree::Delimited(_, _, Delimiter::Parenthesis, types)] = tokens else {
        return None;
    };
    let types = parts(types).into_iter().map(|one| {
        let [TokenTree::Token(name, _), TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _), ty @ ..] = &one[..] else {
            return None;
        };
        let (by, ty) = match ty {
            [TokenTree::Token(Token { kind: TokenKind::And, .. }, _), TokenTree::Token(word, _), ty]
                if word.ident().is_some_and(|(word, _)| word.as_str() == "mut") =>
            {
                (Some(ty::Mutability::Mut), *ty)
            }
            [TokenTree::Token(Token { kind: TokenKind::And, .. }, _), ty] => (Some(ty::Mutability::Not), *ty),
            [ty] => (None, *ty),
            _ => return None,
        };
        if let TokenTree::Delimited(_, _, Delimiter::Bracket, of) = ty {
            let [[TokenTree::Token(of, _)]] = &parts(of).iter().map(|of| &of[..]).collect::<Vec<_>>()[..] else { return None };
            let of = of.ident()?.0;
            return (by == Some(ty::Mutability::Not)).then_some((name.ident()?.0, Picked { by, name: of, is_slice: true, item: None }));
        }
        let TokenTree::Token(ty, _) = ty else { return None };
        let what = match ty.kind {
            TokenKind::Literal(number) if number.kind == LitKind::Integer && number.suffix.is_none() && by.is_none() => {
                number.symbol.as_str().parse::<u64>().ok()?;
                Ident::new(number.symbol, ty.span)
            }
            _ => ty.ident()?.0,
        };
        Some((name.ident()?.0, Picked { by, name: what, is_slice: false, item: None }))
    });
    Some(With { method: method.ident()?.0, types: types.collect::<Option<_>>()? })
}
