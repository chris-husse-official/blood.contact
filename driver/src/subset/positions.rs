//! What may stand where: as a parameter, as a result, and behind a `&` or a `&mut` in either. Each arm asks the module of a
//! kind. Errors are for [`crate::kinds::outcome`], and closures have rules of their own for what they get and give.

use super::{CHANGES_A_COPY, Collector, Plain, PlainKind, Refusal, STAYS, Shape, UNSUPPORTED};
use crate::kinds::data::{Passed, take as data};
use crate::kinds::object::listed;
use crate::kinds::{array, element, option, place, plain, rows, serde, slice, text, tuple};
use crate::reasons;
use rustc_middle::ty::{self, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    pub fn parameter(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        if text::take::is_list_of_texts(ty) {
            return Ok(text::take::list_of_texts());
        }
        if let Some(list) = self.io_slices(ty) {
            return Ok(list);
        }
        let shape = self.shape(ty)?;
        if let Some(why) = self.only_given(ty) {
            return Err(Refusal::of(ty, why));
        }
        match &shape {
            // Rust gets texts and lists of its own.
            Shape::String | Shape::Vec(_) => Ok(shape),
            Shape::Slice { .. } => listed::parameter(self, ty, &shape).map(|()| shape),
            Shape::Scalar(_)
            | Shape::Str
            | Shape::Object(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Value { .. }
            | Shape::Nested(_) => Ok(shape),
            Shape::Cow(_) => data::parameter(self, ty, ty, Passed::ByValue),
            Shape::Rows(_) => rows::take::parameter(self, ty, &shape),
            Shape::Plain(Plain { kind: PlainKind::Option, variants, .. }) => {
                option::take::parameter(self, ty, &variants[1].fields[0].shape, &shape)
            }
            Shape::Plain(_) => plain::take::parameter(self, ty, &shape),
            Shape::Ref { mutable: true, to } => self.changed_parameter(ty, to, &shape),
            Shape::Ref { mutable: false, to } => self.lent_parameter(ty, to, &shape),
            // No type is one of these by itself.
            Shape::Copied(_) | Shape::Message { .. } | Shape::Definition(_) | Shape::Closure(_) => Ok(shape),
        }
    }

    /// The parameter `&mut` of `to`.
    pub fn changed_parameter(&self, ty: Ty<'tcx>, to: &Shape, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
        match to {
            Shape::Str if text::take::is_changed_text(ty) => Ok(shape.clone()),
            Shape::Object(_) => Ok(shape.clone()),
            // Rust changes a copy, and Blood gets that back.
            Shape::String | Shape::Vec(_) | Shape::Scalar(_) | Shape::Nested(_) => Ok(shape.clone()),
            // A value of Blood is Rust's during the call, and back at its end.
            Shape::Element { .. } => Ok(shape.clone()),
            Shape::Plain(_) => plain::take::changed_parameter(self, ty, to, shape),
            Shape::Values { .. } => Ok(shape.clone()),
            Shape::Str | Shape::Slice { .. } => Err(Refusal::of(ty, reasons::advised(slice::take::BORROWS_TWICE))),
            Shape::Rows(_) => Err(Refusal::of(ty, reasons::advised(rows::take::LENT))),
            Shape::Cow(_)
            | Shape::Value { .. }
            | Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Message { .. }
            | Shape::Definition(_)
            | Shape::Closure(_) => Err(Refusal::of(ty, CHANGES_A_COPY)),
        }
    }

    /// The parameter `&` of `to`.
    fn lent_parameter(&self, ty: Ty<'tcx>, to: &Shape, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
        let ty::Ref(_, of, _) = *ty.kind() else { unreachable!("only a borrow is lent") };
        match to {
            Shape::Object(_) | Shape::Value { .. } | Shape::Element { .. } | Shape::Scalar(_) => {
                Ok(shape.clone())
            }
            Shape::Values { number, name } => Ok(element::take::lent_list(*number, name)),
            Shape::Str | Shape::Slice { .. } => Err(Refusal::of(ty, reasons::advised(slice::take::BORROWS_TWICE))),
            Shape::Rows(_) => Err(Refusal::of(ty, reasons::advised(rows::take::LENT))),
            Shape::String | Shape::Vec(_) | Shape::Cow(_) => data::parameter(self, ty, of, Passed::ByRef),
            Shape::Plain(_) => plain::take::lent_parameter(self, ty, of, to, shape),
            // Behind a `&` there is none of these.
            Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Nested(_)
            | Shape::Message { .. }
            | Shape::Definition(_)
            | Shape::Closure(_) => Err(Refusal::of(ty, UNSUPPORTED)),
        }
    }

    /// What crosses for a result, which can borrow.
    pub fn result(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let shape = self.shape(ty)?;
        match (&shape, ty.kind()) {
            (Shape::Plain(plain), kind) => match (&plain.kind, kind) {
                (PlainKind::Option, ty::Adt(_, args)) => option::take::result(self, args),
                (PlainKind::Tuple, ty::Tuple(parts)) => tuple::take::result(self, ty, parts, &shape),
                (PlainKind::Several, &ty::Array(of, _)) => {
                    array::take::result(self, of, plain.variants[0].fields.len())
                }
                (PlainKind::Option | PlainKind::Tuple | PlainKind::Several, _) => {
                    unreachable!("another type")
                }
                (
                    PlainKind::Unit
                    | PlainKind::Never
                    | PlainKind::Struct(_)
                    | PlainKind::Enum(_)
                    | PlainKind::Ordering
                    | PlainKind::Bound
                    | PlainKind::Outcome
                    | PlainKind::Boxed
                    | PlainKind::Range
                    | PlainKind::RangeInclusive
                    | PlainKind::Array
                    | PlainKind::Parts(_),
                    _,
                ) => Ok(shape),
            },
            (Shape::Ref { mutable: true, to }, _) => place::take::result(ty, to, &shape),
            (Shape::Ref { mutable: false, to }, _) => self.lent_result(ty, to, &shape),
            (Shape::Nested(nested), _) => data::result(ty, nested, &shape),
            // A `&mut` slice, too: that is `Places<T>`, for many values of Blood, or for numbers and the like, and `X.Muts` for objects.
            (Shape::Slice { .. }, _) => Ok(shape),
            (
                Shape::Scalar(_)
                | Shape::Str
                | Shape::String
                | Shape::Vec(_)
                | Shape::Cow(_)
                | Shape::Object(_)
                | Shape::Element { .. }
                | Shape::Values { .. }
                | Shape::Rows(_)
                | Shape::Value { .. },
                _,
            ) => Ok(shape),
            // No type is one of these by itself.
            (Shape::Copied(_) | Shape::Message { .. } | Shape::Definition(_) | Shape::Closure(_), _) => {
                Ok(shape)
            }
        }
    }

    /// The result `&` of `to`.
    fn lent_result(&self, ty: Ty<'tcx>, to: &Shape, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
        let ty::Ref(_, of, _) = *ty.kind() else { unreachable!("only a borrow is lent") };
        match to {
            Shape::Element { .. } => Ok(shape.clone()),
            Shape::Values { number, name } => Ok(element::take::lent_list(*number, name)),
            Shape::Rows(_) => Err(Refusal::of(ty, reasons::advised(rows::take::STAYS_IN_RUST))),
            Shape::Object(object) if object.drop_symbol.is_some() => Ok(shape.clone()),
            Shape::String => Ok(Shape::Str),
            Shape::Cow(owned) if matches!(**owned, Shape::String) => Ok(Shape::Str),
            Shape::Vec(_) | Shape::Cow(_) => slice::take::lent_result(self, of),
            Shape::Value { .. } => Err(Refusal::of(ty, reasons::advised(serde::take::LENT))),
            Shape::Plain(_) => plain::take::lent_result(self, ty, of, to),
            Shape::Object(_) | Shape::Scalar(_) | Shape::Str | Shape::Slice { .. } => {
                plain::take::copied(self, ty, of)
            }
            // Behind a `&` there is none of these.
            Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Nested(_)
            | Shape::Message { .. }
            | Shape::Definition(_)
            | Shape::Closure(_) => Err(Refusal::of(ty, reasons::advised(STAYS))),
        }
    }
}
