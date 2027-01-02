//! What a call gives: the result and the error, of a future what it gives in the end.

use super::function::Asked;
use super::{Collector, Refusal, Shape};
use crate::generic;
use crate::kinds::{outcome, parts, scalar};
use crate::reasons;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{FnSig, Ty};

pub struct Gives<'tcx> {
    /// Whether the call gives a future.
    pub is_future: bool,
    /// The type that the call gives in the end.
    pub output: Ty<'tcx>,
    /// That type, or `T` if it is a `Result<T, E>`.
    pub ok: Ty<'tcx>,
    pub result: Shape,
    pub error: Option<Shape>,
    error_type: Option<Ty<'tcx>>,
    /// The type that gives the error its name, if it has one.
    pub message_type: Option<DefId>,
    /// Whether `output` is an `Option<Result<T, E>>` that crosses as a `Result<Option<T>, E>`.
    pub is_turned: bool,
    /// Whether it may be a part of an object that Rust may copy, which it has for the call only.
    pub is_of_copy: bool,
}

impl<'tcx> Gives<'tcx> {
    /// The types of the result and of the error, with what Blood gets for each.
    pub fn outputs(&self) -> Vec<(Ty<'tcx>, &Shape)> {
        [(self.ok, &self.result)].into_iter().chain(self.error_type.zip(self.error.as_ref())).collect()
    }

    /// Calls `f` with the same, to change what Blood gets.
    pub fn each_output(&mut self, mut f: impl FnMut(Ty<'tcx>, &mut Shape)) {
        f(self.ok, &mut self.result);
        if let Some((ty, shape)) = self.error_type.zip(self.error.as_mut()) {
            f(ty, shape);
        }
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// `is_polled`: see [`crate::kinds::poll`]. The result of `signature` is then what it gives in the end.
    pub fn gives(&self, asked: &Asked<'_, 'tcx>, signature: FnSig<'tcx>, is_polled: bool) -> Result<Gives<'tcx>, String> {
        let item = asked.item;
        let future_gives = if is_polled { None } else { self.future_output(item, signature.output()) };
        let output = future_gives.unwrap_or(signature.output());
        let turned = self.turned(output);
        let (ok, error) = match turned {
            Some((some, error)) => (some, Some(error)),
            None => outcome::take::split(self, output),
        };
        let result = if asked.takes_apart() {
            parts::take::result(self, ok, asked.owner.expect("a method"))
        } else if ok.is_never() {
            Ok(scalar::take::never())
        } else {
            self.result(ok)
        };
        let result = result.map_err(|e| if ok.is_ref() { e } else { self.about_value(e) });
        let result = result.map_err(|Refusal { ty, why }| reasons::result(ty, &why))?;
        // The error may be written as `<T as FromStr>::Err`.
        let error = error.map(|e| generic::normalized(self.tcx, item, e));
        let message_type = error.and_then(|e| self.named_error(e));
        let error_type = error;
        let error = error.map(|e| self.error_type(item, e)).transpose()?;
        let (is_future, is_turned) = (is_polled || future_gives.is_some(), turned.is_some());
        Ok(Gives { is_future, output, ok, result, error, error_type, message_type, is_turned, is_of_copy: false })
    }
}
