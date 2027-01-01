//! What a function that is started may take, and what becomes of it: the operation outlives the call.

use crate::borrows;
use crate::subset::{Collector, Function, Object, Shape};
use rustc_middle::ty::{self, FnSig};

impl<'tcx> Collector<'_, 'tcx> {
    /// Which parameters are lent to the operation, and which it has for itself until it ends, by their numbers. Or why one
    /// cannot be either.
    pub(super) fn parameters_to_start(
        &self,
        signature: FnSig<'tcx>,
        function: &Function,
    ) -> Result<(Vec<usize>, Vec<usize>), String> {
        let (mut lent, mut taken) = (Vec::new(), Vec::new());
        for (i, (name, shape)) in function.parameters.iter().enumerate() {
            let shape = shape.optional().unwrap_or(shape);
            // A call that waits polls the future on the caller's thread until it is done, so it may have the closure.
            if let Shape::Closure(closure) = shape
                && closure.kept.is_none()
            {
                return Err(format!(
                    "`{name}` is a closure that Blood lends until the call ends: ask for `Send + 'static`, and Blood \
                     gives one away"
                ));
            }
            let ty = match signature.inputs()[i].kind() {
                ty::Adt(adt, args) if self.is_option(*adt) => args.type_at(0),
                _ => signature.inputs()[i],
            };
            if shape.changed_buffer().is_some() {
                return Err(format!(
                    "`{name}` is a list or a text that Rust makes longer, and Blood gets it back at the end of a call: \
                     start a function that fills a `&mut [u8]`, or one that returns what it has read"
                ));
            }
            // Rust has their bits, and gives them back when the call ends.
            let lends_values = match shape {
                Shape::Slice { element, .. } => element.holds_element(),
                Shape::Ref { to, .. } => matches!(**to, Shape::Values { .. }),
                _ => false,
            };
            if lends_values {
                return Err(format!(
                    "`{name}` lends values that stay Blood's: take a `Vec` of them by value to start it"
                ));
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
            // What a reference leads to is lent or copied, but nothing below that is.
            let target = match ty.kind() {
                ty::Ref(_, target, _) => *target,
                _ => ty,
            };
            if !borrows::lifetimes(self.tcx, target).is_empty() {
                return Err(format!(
                    "`{name}` holds a borrow of its own, which would have to outlive the call"
                ));
            }
            match shape {
                Shape::Slice { mutable: true, .. } => taken.push(i),
                Shape::Ref { mutable: true, to } => match &**to {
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
                    if let Shape::Object(Object { drop_symbol: Some(_), .. }) = **to {
                        lent.push(i);
                    }
                }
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
        Ok((lent, taken))
    }
}
