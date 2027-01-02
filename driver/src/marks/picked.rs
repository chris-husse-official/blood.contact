//! The types that a mark picks for the parameters of a function: `with = [layer(L = Retry), load(P = (u32, &str))]`.

use super::{in_module, parts};
use crate::erased;
use crate::kinds::closure::by_trait::is_mark;
use rustc_ast::token::{Delimiter, LitKind, Token, TokenKind};
use rustc_ast::tokenstream::TokenTree;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::{DefId, LocalDefId};
use rustc_middle::ty::{self, TyCtxt};
use rustc_span::{Ident, Span, Symbol, kw};
use std::fmt;

/// The types that a mark picks for one method: `layer(L = Retry)`.
#[derive(Clone)]
pub struct With {
    pub method: Ident,
    /// What is picked for each type parameter, or for the argument whose type is one.
    pub types: Vec<(Ident, Picked)>,
    /// Whether the last type alone does not say which of the picks for the method this is.
    needs_all: bool,
}

#[derive(Clone)]
pub struct Picked {
    pub by: Option<ty::Mutability>,
    pub of: PickedType,
}

/// No type has such a name.
const LIKE: &str = "like";

#[derive(Clone)]
pub enum PickedType {
    /// `_`: what Blood gets without a mark.
    Any,
    /// `like`: anything of Blood's that is like the key which a bound names.
    Like,
    /// The value of a `const` parameter.
    Number(u64),
    /// `item` is none for a type of the language, as `u64`, and for `String`.
    Named { name: Ident, item: Option<DefId> },
    /// `[u8]`, by the type of its elements.
    Slice(Ident),
    Tuple(Vec<Picked>),
    /// What a closure gets and gives, where a trait has that in a parameter: `M = fn(u32) -> bool`.
    Function { inputs: Vec<Picked>, output: Option<Box<Picked>> },
    /// A closure of Blood's: `R = FnMut`.
    Closure(Ident),
}

impl Picked {
    pub fn number(&self) -> Option<u64> {
        if let PickedType::Number(number) = self.of { Some(number) } else { None }
    }

    pub fn is_any(&self) -> bool {
        matches!(self.of, PickedType::Any)
    }

    pub fn is_closure(&self) -> bool {
        matches!(self.of, PickedType::Closure(_))
    }

    /// The types of crates in it.
    pub fn items(&self) -> Vec<DefId> {
        match &self.of {
            PickedType::Named { item, .. } => item.iter().copied().collect(),
            PickedType::Tuple(parts) => parts.iter().flat_map(Picked::items).collect(),
            PickedType::Function { inputs, output } => inputs.iter().chain(output.as_deref()).flat_map(Picked::items).collect(),
            PickedType::Any | PickedType::Like | PickedType::Number(_) | PickedType::Slice(_) | PickedType::Closure(_) => Vec::new(),
        }
    }

    /// What it is in the name of a method.
    fn word(&self) -> String {
        match &self.of {
            PickedType::Any => String::new(),
            PickedType::Like => LIKE.into(),
            PickedType::Number(number) => number.to_string(),
            PickedType::Named { name, .. } | PickedType::Slice(name) | PickedType::Closure(name) => {
                let mut word = String::new();
                for (i, c) in name.as_str().char_indices() {
                    if i > 0 && c.is_uppercase() {
                        word.push('_');
                    }
                    word.extend(c.to_lowercase());
                }
                word
            }
            PickedType::Function { inputs, output: None } if inputs.is_empty() => "unit".into(),
            PickedType::Function { inputs, output } => inputs.iter().chain(output.as_deref()).map(Picked::word).collect::<Vec<_>>().join("_"),
            PickedType::Tuple(parts) if parts.is_empty() => "unit".into(),
            PickedType::Tuple(parts) => {
                // What stands beside it only says by which `impl` it is one.
                let functions: Vec<_> = parts.iter().filter(|part| matches!(part.of, PickedType::Function { .. })).collect();
                let all = if functions.is_empty() { parts.iter().collect() } else { functions };
                all.into_iter().map(Picked::word).collect::<Vec<_>>().join("_")
            }
        }
    }

    /// Looks the names up in the module of `user`, or says which one is no type there.
    fn resolve(&mut self, tcx: TyCtxt<'_>, user: LocalDefId) -> Result<(), (Span, String)> {
        match &mut self.of {
            PickedType::Any | PickedType::Like | PickedType::Number(_) | PickedType::Closure(_) => Ok(()),
            PickedType::Slice(name) => match erased::simple(tcx, name.name) {
                Some(_) => Ok(()),
                None => Err((name.span, "a slice in `with` is one of numbers or of texts, as `&[u8]`".into())),
            },
            PickedType::Named { name, .. } if erased::simple(tcx, name.name).is_some() => Ok(()),
            PickedType::Named { name, item } => {
                let is_type = |kind| matches!(kind, DefKind::Struct | DefKind::Enum | DefKind::Union | DefKind::TyAlias);
                *item = in_module(tcx, user, *name, is_type);
                item.map(|_| ()).ok_or_else(|| (name.span, format!("there is no type `{name}` in this module")))
            }
            PickedType::Tuple(parts) => parts.iter_mut().try_for_each(|part| part.resolve(tcx, user)),
            PickedType::Function { inputs, output } => inputs.iter_mut().chain(output.as_deref_mut()).try_for_each(|part| part.resolve(tcx, user)),
        }
    }
}

impl With {
    /// The type that is picked last.
    pub fn last(&self) -> &Picked {
        &self.types.last().expect("a mark without a type is none").1
    }

    /// What the method is called where the mark has `all` of it. One that takes a closure is another, and not another type: the
    /// only one beside it keeps its name.
    pub fn name_among<'a>(&self, all: impl Iterator<Item = &'a With> + Clone) -> Symbol {
        let is_closure = |with: &With| with.types.iter().any(|(_, picked)| picked.is_closure());
        let is_only = all.clone().count() < 2 || !is_closure(self) && all.filter(|with| !is_closure(with)).count() < 2;
        if is_only { self.method.name } else { self.name() }
    }

    /// What the method is called if there is more than one of it: `layer_retry`.
    pub fn name(&self) -> Symbol {
        let words: Vec<String> = match self.needs_all {
            true => self.types.iter().map(|(_, picked)| picked.word()).filter(|word| !word.is_empty()).collect(),
            false => vec![self.last().word()],
        };
        match &words[..] {
            [] => self.method.name,
            [word] if word.is_empty() => self.method.name,
            words => Symbol::intern(&format!("{}_{}", self.method, words.join("_"))),
        }
    }
}

impl fmt::Display for Picked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.by {
            Some(mutability) if mutability.is_mut() => write!(f, "&mut ")?,
            Some(_) => write!(f, "&")?,
            None => {}
        }
        match &self.of {
            PickedType::Any => write!(f, "_"),
            PickedType::Like => write!(f, "{LIKE}"),
            PickedType::Number(number) => write!(f, "{number}"),
            PickedType::Named { name, .. } | PickedType::Closure(name) => write!(f, "{name}"),
            PickedType::Slice(name) => write!(f, "[{name}]"),
            PickedType::Tuple(parts) => {
                let all: Vec<_> = parts.iter().map(ToString::to_string).collect();
                write!(f, "({}{})", all.join(", "), if all.len() == 1 { "," } else { "" })
            }
            PickedType::Function { inputs, output } => {
                let all: Vec<_> = inputs.iter().map(ToString::to_string).collect();
                write!(f, "fn({})", all.join(", "))?;
                output.iter().try_for_each(|output| write!(f, " -> {output}"))
            }
        }
    }
}

/// Looks up what `all` names in the module of `user`, or says which one is no type there.
pub fn resolve(tcx: TyCtxt<'_>, user: LocalDefId, all: &mut [With]) -> Result<(), (Span, String)> {
    all.iter_mut().flat_map(|with| &mut with.types).try_for_each(|(_, picked)| picked.resolve(tcx, user))
}

/// The elements of `with = [..]`.
pub fn read(elements: &[Vec<&TokenTree>]) -> Option<Vec<With>> {
    let mut all = elements.iter().map(|one| with(one)).collect::<Option<Vec<With>>>()?;
    for i in 0..all.len() {
        let is_same = |other: &With| other.method.name == all[i].method.name && other.last().word() == all[i].last().word();
        all[i].needs_all = all.iter().enumerate().any(|(k, other)| k != i && is_same(other));
    }
    Some(all)
}

/// `method(T = Type, argument = &mut Other)`
fn with(tokens: &[&TokenTree]) -> Option<With> {
    let [TokenTree::Token(method, _), TokenTree::Delimited(_, _, Delimiter::Parenthesis, types)] = tokens else {
        return None;
    };
    let types = parts(types).into_iter().map(|one| {
        let [TokenTree::Token(name, _), TokenTree::Token(Token { kind: TokenKind::Eq, .. }, _), ty @ ..] = &one[..] else {
            return None;
        };
        Some((name.ident()?.0, picked(ty)?))
    });
    Some(With { method: method.ident()?.0, types: types.collect::<Option<_>>()?, needs_all: false })
}

/// Whether a type can be a part of another. What is a number, a closure or open says nothing there.
fn is_part(part: &Picked) -> bool {
    !part.is_any() && !part.is_closure() && part.number().is_none()
}

fn picked(tokens: &[&TokenTree]) -> Option<Picked> {
    if let [TokenTree::Token(word, _), TokenTree::Delimited(_, _, Delimiter::Parenthesis, inputs), gives @ ..] = tokens
        && word.is_keyword(kw::Fn)
    {
        let inputs = parts(inputs).iter().filter(|part| !part.is_empty()).map(|part| picked(part).filter(is_part)).collect::<Option<_>>()?;
        let output = match gives {
            [] => None,
            [TokenTree::Token(Token { kind: TokenKind::RArrow, .. }, _), gives @ ..] => Some(Box::new(picked(gives).filter(is_part)?)),
            _ => return None,
        };
        return Some(Picked { by: None, of: PickedType::Function { inputs, output } });
    }
    let (by, ty) = match tokens {
        [TokenTree::Token(Token { kind: TokenKind::And, .. }, _), TokenTree::Token(word, _), ty]
            if word.ident().is_some_and(|(word, _)| word.as_str() == "mut") =>
        {
            (Some(ty::Mutability::Mut), *ty)
        }
        [TokenTree::Token(Token { kind: TokenKind::And, .. }, _), ty] => (Some(ty::Mutability::Not), *ty),
        [ty] => (None, *ty),
        _ => return None,
    };
    let of = match ty {
        TokenTree::Delimited(_, _, Delimiter::Bracket, of) if by == Some(ty::Mutability::Not) => {
            let [[TokenTree::Token(of, _)]] = &parts(of).iter().map(|of| &of[..]).collect::<Vec<_>>()[..] else {
                return None;
            };
            PickedType::Slice(of.ident()?.0)
        }
        TokenTree::Delimited(_, _, Delimiter::Parenthesis, of) if of.is_empty() => PickedType::Tuple(Vec::new()),
        TokenTree::Delimited(_, _, Delimiter::Parenthesis, of) => {
            let all = parts(of).iter().map(|part| picked(part)).collect::<Option<Vec<_>>>()?;
            // `(T)` is no tuple.
            let has_comma = of.iter().any(|t| matches!(t, TokenTree::Token(Token { kind: TokenKind::Comma, .. }, _)));
            (has_comma && all.iter().all(is_part)).then_some(PickedType::Tuple(all))?
        }
        TokenTree::Delimited(..) => return None,
        TokenTree::Token(ty, _) => match ty.kind {
            TokenKind::Literal(number)
                if number.kind == LitKind::Integer && number.suffix.is_none() && by.is_none() =>
            {
                PickedType::Number(number.symbol.as_str().parse().ok()?)
            }
            _ => match ty.ident()?.0 {
                name if name.name == kw::Underscore => PickedType::Any,
                name if name.as_str() == LIKE => PickedType::Like,
                name if by.is_none() && is_mark(name.name) => PickedType::Closure(name),
                name => PickedType::Named { name, item: None },
            },
        },
    };
    Some(Picked { by, of })
}
