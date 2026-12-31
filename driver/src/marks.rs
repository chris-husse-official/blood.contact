//! The `blood::` marks: what they expose, and which of them are mistakes.

use crate::erased;
use rustc_ast::token::{Delimiter, Token, TokenKind};
use rustc_ast::tokenstream::TokenTree;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_hir::{AttrArgs, Attribute, HirId, Node, UseKind};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Ident, Span, Symbol};

pub struct Marked {
    pub types: Vec<ExposedType>,
    pub functions: Vec<DefId>,
    /// The functions that run a future to its end, and that let one go on by itself.
    pub block_on: Option<DefId>,
    pub spawn: Option<DefId>,
}

pub struct ExposedType {
    pub item: DefId,
    /// The `pub type` that gives a generic type its parameters, if there is one.
    pub alias: Option<DefId>,
    /// Its name in Blood.
    pub name: Symbol,
    /// Where the consumer crate defines or re-exports it.
    pub span: Span,
    pub methods: Methods,
    /// The type parameters of the `pub type`: Blood gives them, see [`erased`].
    pub elements: Vec<Symbol>,
}

impl ExposedType {
    /// What the consumer crate calls it by.
    pub fn named(&self) -> DefId {
        self.alias.unwrap_or(self.item)
    }

    /// The type, with the lifetimes of [`Self::named`] and a stand-in for each of its type parameters.
    pub fn ty<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Ty<'tcx> {
        self.sized(tcx, erased::WORDS)
    }

    /// The same for values of Blood with `size` words.
    pub fn sized<'tcx>(&self, tcx: TyCtxt<'tcx>, size: usize) -> Ty<'tcx> {
        let ty = tcx.type_of(self.named());
        if self.elements.is_empty() {
            return ty.instantiate_identity();
        }
        let own = |p: &ty::GenericParamDef| tcx.mk_param_from_def(p);
        ty.instantiate(tcx, erased::arguments(tcx, self.named(), size, own))
    }
}

/// Which of the type's public inherent methods Blood gets.
pub enum Methods {
    /// `blood::visible`: every method that is not marked `blood::skip`.
    All,
    /// `blood::expose`: every method that can cross.
    Possible,
    /// `blood::expose(methods = [..])`
    Listed(Vec<Ident>),
}

/// Finds the marked items. Marks that make no sense are reported as compile errors.
pub fn collect(tcx: TyCtxt<'_>) -> Marked {
    check(tcx);
    let mut marked = Marked { types: Vec::new(), functions: Vec::new(), block_on: None, spawn: None };
    for local in tcx.hir_crate_items(()).definitions() {
        let item = local.to_def_id();
        match tcx.def_kind(item) {
            DefKind::Struct | DefKind::Enum if is_marked(tcx, item, "visible") => {
                let (name, span) = (tcx.item_name(item), tcx.def_span(item));
                marked.types.push(ExposedType {
                    item,
                    alias: None,
                    name,
                    span,
                    methods: Methods::All,
                    elements: Vec::new(),
                });
            }
            DefKind::Fn if is_marked(tcx, item, "visible") => marked.functions.push(item),
            DefKind::Fn if is_marked(tcx, item, "block_on") => {
                only(tcx, &mut marked.block_on, item, "block_on")
            }
            DefKind::Fn if is_marked(tcx, item, "spawn") => only(tcx, &mut marked.spawn, item, "spawn"),
            DefKind::Use => marked.types.extend(re_exported(tcx, local)),
            DefKind::TyAlias => marked.types.extend(with_parameters(tcx, local)),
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
                    "blood::visible" | "blood::skip" | "blood::block_on" | "blood::spawn"
                        if !attribute.is_word() =>
                    {
                        "takes no arguments"
                    }
                    "blood::visible" => match kind {
                        Some(DefKind::Struct | DefKind::Enum | DefKind::Fn) => continue,
                        _ => "belongs on a struct, an enum or a free function",
                    },
                    "blood::block_on" | "blood::spawn" => match kind {
                        Some(DefKind::Fn) => continue,
                        _ => "belongs on the free function that hands a future to your runtime",
                    },
                    "blood::expose" => match kind {
                        Some(DefKind::Use | DefKind::TyAlias) => continue,
                        _ => {
                            "belongs on the `pub use` of a type from another crate, or on a `pub type` for a \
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
                         `blood::block_on` or `blood::spawn` for futures"
                    }
                };
                tcx.dcx().span_err(attribute.span(), format!("`{name}` {problem}"));
            }
        }
    }
}

/// The type that a `use` marked `blood::expose` names.
fn re_exported(tcx: TyCtxt<'_>, item: LocalDefId) -> Option<ExposedType> {
    let (mark, methods) = expose(tcx, item)?;
    let error = |span, message: &str| {
        tcx.dcx().span_err(span, message.to_string());
        None
    };
    let (path, kind) = tcx.hir_expect_item(item).expect_use();
    let UseKind::Single(name) = kind else {
        return error(mark, "`blood::expose` takes one type at a time: give each its own `pub use`");
    };
    let span = tcx.def_span(item);
    match path.res.type_ns {
        Some(Res::Def(DefKind::Struct | DefKind::Enum, def)) if def.is_local() => {
            error(span, &format!("`{name}` is a type of this crate: mark its definition `#[blood::visible]`"))
        }
        Some(Res::Def(DefKind::Struct | DefKind::Enum, def)) => {
            Some(ExposedType { item: def, alias: None, name: name.name, span, methods, elements: Vec::new() })
        }
        _ => error(span, &format!("`{name}` is no struct or enum, and `blood::expose` takes nothing else")),
    }
}

/// The type that a `type` marked `blood::expose` stands for.
fn with_parameters(tcx: TyCtxt<'_>, item: LocalDefId) -> Option<ExposedType> {
    let (_, methods) = expose(tcx, item)?;
    let (alias, name, span) = (item.to_def_id(), tcx.item_name(item.to_def_id()), tcx.def_span(item));
    let ty = tcx.type_of(alias).instantiate_identity();
    let problem = match ty.kind() {
        _ if tcx
            .generics_of(alias)
            .own_params
            .iter()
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
            let elements = types.map(|p| p.name).collect();
            return Some(ExposedType { item: adt.did(), alias: Some(alias), name, span, methods, elements });
        }
        _ => "is no struct or enum, and `blood::expose` takes nothing else",
    };
    tcx.dcx().span_err(span, format!("`{name}` {problem}"));
    None
}

/// Where the mark `blood::expose` of the item stands, if it has one, and the methods that it says.
fn expose(tcx: TyCtxt<'_>, item: LocalDefId) -> Option<(Span, Methods)> {
    let marks = marks(tcx, item.to_def_id(), "expose");
    let mark = marks.first()?;
    let error = |span, message: &str| {
        tcx.dcx().span_err(span, message.to_string());
        None
    };
    if let Some(second) = marks.get(1) {
        return error(second.span(), "`blood::expose` stands here twice");
    }
    let Some(methods) = methods(mark) else {
        return error(
            mark.span(),
            "`blood::expose` takes nothing, or the methods to expose: `methods = [first, second]`",
        );
    };
    if let Methods::Listed(names) = &methods
        && let Some((_, second)) =
            names.iter().enumerate().find(|(i, n)| names[..*i].iter().any(|m| m.name == n.name))
    {
        return error(second.span, &format!("`{second}` is listed twice"));
    }
    Some((mark.span(), methods))
}

/// The arguments of `blood::expose`, or `None` if they are anything but `methods = [first, second]`.
fn methods(mark: &Attribute) -> Option<Methods> {
    let AttrArgs::Delimited(arguments) = &mark.get_normal_item().args else {
        return mark.is_word().then_some(Methods::Possible);
    };
    let arguments: Vec<&TokenTree> = arguments.tokens.iter().collect();
    let [
        TokenTree::Token(key, _),
        TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _),
        TokenTree::Delimited(_, _, Delimiter::Bracket, list),
    ] = arguments[..]
    else {
        return None;
    };
    if key.ident()?.0.as_str() != "methods" {
        return None;
    }
    let mut names = Vec::new();
    for (i, token) in list.iter().enumerate() {
        match token {
            TokenTree::Token(name, _) if i % 2 == 0 => names.push(name.ident()?.0),
            TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _) => {}
            _ => return None,
        }
    }
    Some(Methods::Listed(names))
}
