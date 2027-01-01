//! `Result<T, E>`: as the result of a function, where `T` and `E` cross each by itself, and inside of data of any size. An
//! error is plain data, or else its text.

use crate::erased;
use crate::generic;
use crate::kinds::data::{Added, Data, NotData};
use crate::subset::{Collector, Function, Plain, PlainKind, Shape};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, TypingEnv};
use rustc_span::sym;
use std::collections::BTreeMap;

impl<'tcx> Collector<'_, 'tcx> {
    pub fn is_result(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Result, adt.did())
    }

    /// `Option<T>` and `E` for an `Option<Result<T, E>>` that cannot cross as data: a stream or a set of tasks gives
    /// those.
    pub fn turned(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, Ty<'tcx>)> {
        let ty::Adt(option, args) = *ty.kind() else { return None };
        let ty::Adt(result, of) = *args.types().next()?.kind() else { return None };
        if !self.is_option(option) || !self.is_result(result) || self.result(ty).is_ok() {
            return None;
        }
        let some = Ty::new_adt(self.tcx, option, self.tcx.mk_args(&[of.type_at(0).into()]));
        Some((some, of.type_at(1)))
    }

    /// The error `ty` of the function `item`: plain data, or else its text.
    pub fn error_type(&self, item: DefId, ty: Ty<'tcx>) -> Result<Shape, String> {
        let tcx = self.tcx;
        let env = TypingEnv::non_body_analysis(tcx, item);
        // Whatever a result can be, if it is a value of its own and more than a text.
        if let Ok(shape) = self.result(ty)
            && !shape.borrows()
            && !self.data_type(ty).is_ok_and(|data| data.is_text())
        {
            return Ok(shape);
        }
        let mut unexposed = Vec::new();
        match (self.data(ty, &mut unexposed), unexposed.first()) {
            (None | Some(Shape::String | Shape::Cow(_)), _) | (_, None) => {}
            (Some(Shape::Plain(Plain { kind: PlainKind::Tuple | PlainKind::Array, .. })), _) => {}
            (Some(_), Some(part)) => {
                let part_path = tcx.def_path_str(part);
                let how = self.how_to_expose(*part);
                return Err(format!("the error `{ty}` is plain data, but `{part_path}` {how}"));
            }
        }

        let named = self.named_error(ty);
        // A generic one can have a name for other parameters, which leaves it unnamed with these.
        let is_named =
            |item| !tcx.generics_of(item).requires_monomorphization(tcx) || self.result(ty).is_ok();
        if named.is_some_and(|item| self.exposed(item).is_some() && is_named(item)) {
            return Err(format!(
                "the error `{ty}` borrows, and an error can only be a value of its own: remove its mark, and Blood \
                 gets its text"
            ));
        }
        let simple = named.map_or("Message".into(), |item| tcx.item_name(item).to_string());
        let instead = "return another error, such as a `String`";
        let clash = |name: &str| match self.messages.get(name) {
            Some((other, function)) if *other != named => {
                Some((format!("the error of `{function}`"), format!("{instead}, from one of the two")))
            }
            _ => self.types.iter().find(|t| t.name.as_str() == name).map(|t| {
                let how = self.another_name(t).unwrap_or(format!("rename `{name}`"));
                (format!("`{}`", tcx.def_path_str(t.item)), format!("{how}, or {instead}"))
            }),
        };
        // `watch::error::SendError` next to `mpsc::error::SendError` is `WatchSendError`.
        let is_taken = |name: &str| {
            self.messages.get(name).is_some_and(|(other, _)| *other != named)
                || self.types.iter().any(|t| t.name.as_str() == name)
        };
        let longer = named.filter(|_| is_taken(&simple)).and_then(|item| self.with_module(item));
        let name = longer.filter(|name| !is_taken(name)).unwrap_or(simple);
        if let Some((other, how)) = clash(&name) {
            return Err(format!(
                "the error `{ty}` crosses as its text under the name `{name}`, which {other} has already: {how}"
            ));
        }

        let implements = |name| {
            let item = tcx.get_diagnostic_item(name).expect("a trait of the standard library");
            generic::implements(tcx, env, item, ty).then_some(item)
        };
        let has_display = implements(sym::Display).is_some();
        // An error comes from a function that need not have asked for the text of its values.
        let text = implements(sym::Display).or(implements(sym::Debug));
        if text.is_some_and(|of| erased::shows_values(tcx, of, ty)) {
            return Err(format!(
                "the text of the error `{ty}` has that of a value of Blood in it, which this value need not have: \
                 return an error without the value"
            ));
        }
        if text.is_none() {
            return Err(format!(
                "the error `{ty}` is not plain data, and it has no text either: implement `Display` or `Debug`, \
                 for every lifetime"
            ));
        }
        Ok(Shape::Message { name, has_display })
    }

    /// The name of `item` after the one of its module, if that says something: many a module is called `error`.
    pub fn with_module(&self, item: DefId) -> Option<String> {
        let tcx = self.tcx;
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

    /// The type that gives an error its name, if it has one that says something about the error.
    pub fn named_error(&self, ty: Ty<'tcx>) -> Option<DefId> {
        let adt = ty.ty_adt_def()?;
        let is_wrapper = adt.is_box() || self.is_string(adt) || self.is_vec(adt) || self.is_option(adt);
        (!is_wrapper).then_some(adt.did())
    }
}

/// `T` and `E` if the type is a `Result<T, E>`.
pub fn split<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>) -> (Ty<'tcx>, Option<Ty<'tcx>>) {
    match *ty.kind() {
        ty::Adt(adt, args) if c.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
        _ => (ty, None),
    }
}

/// One inside of data of any size.
pub fn look<'tcx>(
    c: &Collector<'_, 'tcx>,
    args: GenericArgsRef<'tcx>,
    added: &mut Added<'tcx>,
) -> Result<Data, NotData<'tcx>> {
    let ok = Box::new(c.look(args.type_at(0), added)?);
    Ok(Data::Result(ok, Box::new(c.look(args.type_at(1), added)?)))
}

/// The errors of `functions` that cross as text, one of each name.
pub fn messages(functions: &[Function]) -> impl Iterator<Item = Shape> {
    let messages = functions.iter().filter_map(|f| match &f.error {
        Some(message @ Shape::Message { name, .. }) => Some((name, message.clone())),
        _ => None,
    });
    messages.collect::<BTreeMap<_, _>>().into_values()
}
