//! `Result<T, E>`: as the result of a function, where `T` and `E` cross each by itself, and inside of data of any size. An
//! error is plain data, or else its text.

use crate::erased;
use crate::generic;
use crate::kinds::data::{Added, Data, NotData};
use crate::kinds::rows::take::has_values;
use crate::reasons;
use crate::subset::{Collector, ErrorText, Field, Function, Plain, PlainKind, Shape, Variant, with_module};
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
        // Whatever a result can be, if it is more than a text.
        if let Ok(shape) = self.result(ty)
            && !matches!(shape, Shape::Str)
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
                return Err(reasons::error_part(ty, part_path, &how));
            }
        }

        let named = self.named_error(ty);
        // A generic one can have a name for other parameters, which leaves it unnamed with these.
        let is_named =
            |item| !tcx.generics_of(item).requires_monomorphization(tcx) || self.result(ty).is_ok();
        if named.is_some_and(|item| self.exposed(item).is_some() && is_named(item)) {
            let why = self.result(ty).err().map_or("crosses as its text".into(), |refusal| refusal.why);
            return Err(reasons::error_as_text(ty, &why));
        }
        let simple = named.map_or("Message".into(), |item| tcx.item_name(item).to_string());
        let simple = self.within.clone() + &simple;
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
        let longer = named.filter(|_| is_taken(&simple)).and_then(|item| with_module(tcx, item));
        let longer = longer.map(|name| self.within.clone() + &name);
        let name = longer.filter(|name| !is_taken(name)).unwrap_or(simple);
        if let Some((other, how)) = clash(&name) {
            return Err(reasons::error_name_taken(ty, &name, &other, &how));
        }

        let implements = |name| {
            let item = tcx.get_diagnostic_item(name).expect("a trait of the standard library");
            generic::implements(tcx, env, item, ty).then_some(item)
        };
        // An error comes from a function that need not have asked for the text of its values.
        let text = implements(sym::Display).or(implements(sym::Debug));
        if text.is_some_and(|of| erased::shows_values(tcx, of, ty)) {
            let why = format!(
                "the text of the error `{ty}` has that of a value of Blood in it, which this value need not have: \
                 return an error without the value"
            );
            return Err(reasons::advised(&why).into());
        }
        // One that has a text for some lifetimes only has none: what makes it could keep what the error borrows.
        let text = if implements(sym::Display).is_some() {
            ErrorText::Display
        } else if text.is_some() {
            ErrorText::Debug
        } else {
            ErrorText::Name(named.map_or_else(|| "an error without a text".into(), |_| name.clone()))
        };
        Ok(Shape::Message { name, text })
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

/// One with a value of a type parameter in it, as a part of something or as a parameter. Any other is data of any size.
pub fn data<'tcx>(c: &Collector<'_, 'tcx>, args: GenericArgsRef<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
    if !args.types().any(|ty| has_values(c, ty)) {
        return None;
    }
    let mut variant = |name: &str, i: usize| {
        let field = Field { name: "0".into(), ident: "0".into(), shape: c.data(args.type_at(i), unexposed)? };
        Some(Variant { name: name.into(), path: format!("rt::result::Result::{name}"), fields: vec![field] })
    };
    let plain = Plain {
        kind: PlainKind::Outcome,
        of: Vec::new(),
        is_packed: false,
        variants: vec![variant("Ok", 0)?, variant("Err", 1)?],
    };
    Some(Shape::Plain(plain))
}
