//! What a function that is started may take, and what becomes of it: the operation outlives the call.
//!
//! - What its result borrows from is lent to the operation, also a text or a slice, and an object as `&mut`: Blood keeps it as
//!   it is until the operation has ended, and after that for as long as the result lives.
//! - An object that borrows is lent as well, for what it borrows: the operation has the object itself.
//! - A value of Blood's behind a `&` is given to the operation.
//! - A closure is given with a state: see [`super::closures`].
//! - Any other `&mut` is the operation's own until it ends, and of any other text or slice it has a copy.

use super::closures;
use crate::borrows;
use crate::subset::{Collector, Function, Object, Shape};
use rustc_middle::ty::{self, FnSig};

/// Whether the function looks at a value of Blood's of which the operation gets the value itself, and ends it: a call only has
/// its bits, and Blood goes on to use it.
pub(super) fn is_given(shape: &Shape) -> bool {
    matches!(shape, Shape::Ref { mutable: false, to } if matches!(**to, Shape::Element { like: false, .. }))
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Which parameters are lent to the operation, which it has for itself until it ends, and which are closures that a call
    /// would lend, by their numbers. Or why one cannot be any of these.
    pub(super) fn parameters_to_start(
        &self,
        signature: FnSig<'tcx>,
        function: &Function,
    ) -> Result<(Vec<usize>, Vec<usize>, Vec<usize>), String> {
        let (mut lent, mut taken, mut kept) = (Vec::new(), Vec::new(), Vec::new());
        for (i, (name, shape)) in function.parameters.iter().enumerate() {
            // Whether the result borrows from it, and not only what it borrows itself.
            let lends = function.borrows.iter().flatten().any(|s| s.parameter == i && s.lifetime.is_none());
            if let Some(Shape::Ref { mutable: true, .. } | Shape::Slice { mutable: true, .. }) = shape.optional() {
                return Err(format!("`{name}` is a `&mut` that may be absent: start a function that takes it for sure"));
            }
            let shape = shape.optional().unwrap_or(shape);
            // A call that waits polls the future on the caller's thread until it is done, so it may have the closure.
            if let Shape::Closure(closure) = shape
                && closure.kept.is_none()
            {
                closures::check(name, closure)?;
                kept.push(i);
            }
            let ty = match signature.inputs()[i].kind() {
                ty::Adt(adt, args) if self.is_option(*adt) => args.type_at(0),
                _ => signature.inputs()[i],
            };
            if shape.changed_buffer().is_some() || matches!(shape.changed_data(), Some(Shape::Nested(_))) {
                return Err(format!(
                    "`{name}` is a list, a text or data that Rust changes, and Blood gets it back at the end of a call: \
                     start a function that fills a `&mut [u8]`, or one that returns what it has read"
                ));
            }
            // Rust has their bits, and gives them back when the call ends.
            let lends_values = match shape {
                Shape::Slice { element, .. } => element.holds_element() || matches!(**element, Shape::Object(_)),
                Shape::Ref { to, .. } => matches!(**to, Shape::Values { .. }),
                _ => false,
            };
            if lends_values {
                return Err(format!(
                    "`{name}` lends values that stay Blood's: take a `Vec` of them by value to start it"
                ));
            }
            // The operation has the value itself: see [`is_given`].
            if is_given(shape) {
                continue;
            }
            // Not even one with a drop is copied: it is lent as its bits.
            if let Shape::Ref { to, .. } = shape
                && to.holds_element()
            {
                return Err(format!("`{name}` is a value that stays Blood's: take it by value to start it"));
            }
            // The wrapper makes these, and nothing in them borrows.
            if let Shape::String | Shape::Vec(_) | Shape::Nested(_) = shape {
                continue;
            }
            // Blood keeps a lender for each lifetime of an object. Nothing else has any below its own `&`.
            let target = match ty.kind() {
                ty::Ref(_, target, _) => *target,
                _ => ty,
            };
            let holds_borrow = borrows::lifetimes(self.tcx, target).iter().any(|lifetime| !lifetime.is_static());
            let is_object = match shape {
                Shape::Ref { to, .. } => matches!(**to, Shape::Object(_)),
                _ => matches!(shape, Shape::Object(_)),
            };
            if holds_borrow && !is_object && !matches!(shape, Shape::Closure(_)) {
                return Err(format!(
                    "`{name}` holds a borrow of its own, which would have to outlive the call"
                ));
            }
            match shape {
                // Blood keeps readers away from an object that is lent as `&mut`, and not from a list.
                Shape::Slice { mutable: true, .. } if lends => {
                    return Err(format!(
                        "its result borrows from `{name}`, which is a `&mut` slice: Blood could read it while the operation \
                         changes it"
                    ));
                }
                Shape::Slice { mutable: true, .. } => taken.push(i),
                Shape::Ref { mutable: true, to } => match &**to {
                    Shape::Object(Object { drop_symbol: Some(_), .. }) if lends => lent.push(i),
                    Shape::Object(Object { drop_symbol: Some(_), .. }) => taken.push(i),
                    _ => {
                        return Err(format!(
                            "`{name}` is a `&mut` of a `Copy` value, which has no place of its own in Blood: take it by \
                             value to start it"
                        ));
                    }
                },
                // A `Copy` value is lent as a temporary copy, so the operation gets one of its own.
                Shape::Ref { mutable: false, to } => {
                    if holds_borrow || matches!(**to, Shape::Object(Object { drop_symbol: Some(_), .. })) {
                        lent.push(i);
                    }
                }
                Shape::Object(_) if holds_borrow => lent.push(i),
                Shape::Str | Shape::Slice { mutable: false, .. } if lends => lent.push(i),
                // The operation has the value itself, or a copy.
                Shape::Scalar(_)
                | Shape::Plain(_)
                | Shape::Str
                | Shape::Slice { mutable: false, .. }
                | Shape::String
                | Shape::Vec(_)
                | Shape::Nested(_)
                | Shape::Object(_)
                | Shape::Closure(_)
                | Shape::Value { .. }
                | Shape::Values { .. }
                | Shape::Element { .. }
                | Shape::Rows(_) => {}
                // Refused as a parameter.
                Shape::Cow(_) | Shape::Copied(_) | Shape::Message { .. } | Shape::Definition(_) => {}
            }
        }
        Ok((lent, taken, kept))
    }
}
