//! The `blood::` marks: what they expose, and which of them are mistakes.

use rustc_ast::token::{Delimiter, Token, TokenKind};
use rustc_ast::tokenstream::TokenTree;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_hir::{AttrArgs, Attribute, HirId, Node, UseKind};
use rustc_middle::ty::TyCtxt;
use rustc_span::{Ident, Span, Symbol};

pub struct Marked {
    pub types: Vec<ExposedType>,
    pub functions: Vec<DefId>,
    pub stand_ins: Vec<StandIn>,
}

/// `blood::expose(as = Num) pub use serde_json::Number`: where data holds the type `item`, Blood has a `by`.
pub struct StandIn {
    pub item: DefId,
    pub by: DefId,
    pub span: Span,
}

pub struct ExposedType {
    pub item: DefId,
    /// Its name in Blood.
    pub name: Symbol,
    /// Where the consumer crate defines or re-exports it.
    pub span: Span,
    pub methods: Methods,
    /// Whether it is marked as `data`: it crosses by value, with every type that its fields reach.
    pub is_data: bool,
}

/// Which of the type's public inherent methods Blood gets.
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
    stand_in: Option<Ident>,
}

/// Finds the marked items. Marks that make no sense are reported as compile errors.
pub fn collect(tcx: TyCtxt<'_>) -> Marked {
    check(tcx);
    let mut marked = Marked { types: Vec::new(), functions: Vec::new(), stand_ins: Vec::new() };
    for local in tcx.hir_crate_items(()).definitions() {
        let item = local.to_def_id();
        match tcx.def_kind(item) {
            DefKind::Struct | DefKind::Enum if is_marked(tcx, item, "visible") => {
                let (name, span) = (tcx.item_name(item), tcx.def_span(item));
                let is_data = marks(tcx, item, "visible").iter().any(|mark| !mark.is_word());
                marked.types.push(ExposedType { item, name, span, methods: Methods::All, is_data });
            }
            DefKind::Fn if is_marked(tcx, item, "visible") => marked.functions.push(item),
            DefKind::Use => re_exported(tcx, local, &mut marked),
            _ => {}
        }
    }
    marked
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
                    "blood::skip" if !attribute.is_word() => "takes no arguments",
                    "blood::visible" if !attribute.is_word() => match (kind, arguments(attribute)) {
                        (
                            Some(DefKind::Struct | DefKind::Enum),
                            Some(Arguments { is_data: true, methods: None, stand_in: None }),
                        ) => continue,
                        _ => "takes no arguments, except `data` on a struct or an enum",
                    },
                    "blood::visible" => match kind {
                        Some(DefKind::Struct | DefKind::Enum | DefKind::Fn) => continue,
                        _ => "belongs on a struct, an enum or a free function",
                    },
                    "blood::expose" => match kind {
                        Some(DefKind::Use) => continue,
                        _ => "belongs on the `pub use` of a type from another crate",
                    },
                    "blood::skip" => match kind {
                        Some(DefKind::AssocFn) if is_exposed_method(tcx, owner.to_def_id()) => continue,
                        _ => {
                            "does nothing here: it belongs on a public method in an `impl` of a visible type"
                        }
                    },
                    _ => {
                        "is not a mark that Blood knows: use `blood::visible`, `blood::expose` or `blood::skip`"
                    }
                };
                tcx.dcx().span_err(attribute.span(), format!("`{name}` {problem}"));
            }
        }
    }
}

/// Adds the type that a `use` marked `blood::expose` names.
fn re_exported(tcx: TyCtxt<'_>, item: LocalDefId, marked: &mut Marked) {
    let marks = marks(tcx, item.to_def_id(), "expose");
    let Some(mark) = marks.first() else { return };
    let error = |span, message: &str| {
        tcx.dcx().span_err(span, message.to_string());
    };
    if let Some(second) = marks.get(1) {
        return error(second.span(), "`blood::expose` stands here twice");
    }
    let (path, kind) = tcx.hir_expect_item(item).expect_use();
    let UseKind::Single(name) = kind else {
        return error(mark.span(), "`blood::expose` takes one type at a time: give each its own `pub use`");
    };
    let Some(Arguments { is_data, methods, stand_in }) = arguments(mark) else {
        return error(
            mark.span(),
            "`blood::expose` takes nothing, `data`, the methods to expose, `methods = [first, second]`, or the \
             type that Blood gets instead, `as = Type`",
        );
    };
    if let Some(names) = &methods
        && let Some((_, second)) =
            names.iter().enumerate().find(|(i, n)| names[..*i].iter().any(|m| m.name == n.name))
    {
        return error(second.span, &format!("`{second}` is listed twice"));
    }
    let span = tcx.def_span(item);
    let def = match path.res.type_ns {
        Some(Res::Def(DefKind::Struct | DefKind::Enum, def)) => def,
        _ => {
            return error(
                span,
                &format!("`{name}` is no struct or enum, and `blood::expose` takes nothing else"),
            );
        }
    };
    if def.is_local() {
        return error(
            span,
            &format!("`{name}` is a type of this crate: mark its definition `#[blood::visible]`"),
        );
    }
    let Some(stand_in) = stand_in else {
        let methods = methods.map_or(Methods::Possible, Methods::Listed);
        return marked.types.push(ExposedType { item: def, name: name.name, span, methods, is_data });
    };
    if is_data || methods.is_some() {
        return error(mark.span(), "`as` stands alone: the type itself does not cross");
    }
    let module = tcx.parent_module_from_def_id(item).to_local_def_id();
    let by = tcx.module_children_local(module).iter().find_map(|child| match child.res {
        Res::Def(DefKind::Struct | DefKind::Enum, by) if child.ident.name == stand_in.name => Some(by),
        _ => None,
    });
    match by {
        Some(by) => marked.stand_ins.push(StandIn { item: def, by, span }),
        None => error(stand_in.span, &format!("there is no struct or enum `{stand_in}` in this module")),
    }
}

/// The arguments of a mark, or `None` if they are anything but some of `data`, `methods = [first, second]` and
/// `as = Type`, each at most once and with commas in between.
fn arguments(mark: &Attribute) -> Option<Arguments> {
    let mut found = Arguments::default();
    let AttrArgs::Delimited(arguments) = &mark.get_normal_item().args else {
        return mark.is_word().then_some(found);
    };
    let is_comma = |t: &&TokenTree| matches!(t, TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _));
    let tokens: Vec<&TokenTree> = arguments.tokens.iter().collect();
    let tokens = match &tokens[..] {
        [rest @ .., last] if is_comma(last) => rest,
        all => all,
    };
    for argument in tokens.split(is_comma) {
        let [TokenTree::Token(key, _), value @ ..] = argument else { return None };
        match (key.ident()?.0.as_str(), value) {
            ("data", []) if !found.is_data => found.is_data = true,
            (
                "methods",
                [
                    TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _),
                    TokenTree::Delimited(_, _, Delimiter::Bracket, list),
                ],
            ) if found.methods.is_none() => {
                let mut names = Vec::new();
                for (i, token) in list.iter().enumerate() {
                    match token {
                        TokenTree::Token(name, _) if i % 2 == 0 => names.push(name.ident()?.0),
                        TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _) => {}
                        _ => return None,
                    }
                }
                found.methods = Some(names);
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
