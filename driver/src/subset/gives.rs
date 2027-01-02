//! What a call gives: the result and the error, of a future what it gives in the end.

use super::function::Asked;
use super::{Collector, Refusal, Shape};
use crate::generic;
use crate::kinds::{outcome, parts};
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
    /// The type that gives the error its name, if it has one.
    pub message_type: Option<DefId>,
    /// Whether `output` is an `Option<Result<T, E>>` that crosses as a `Result<Option<T>, E>`.
    pub is_turned: bool,
}

impl<'tcx> Collector<'_, 'tcx> {
    pub fn gives(&self, asked: &Asked<'_, 'tcx>, signature: FnSig<'tcx>) -> Result<Gives<'tcx>, String> {
        let item = asked.item;
        let future_gives = self.future_output(item, signature.output());
        let output = future_gives.unwrap_or(signature.output());
        let turned = self.turned(output);
        let (ok, error) = match turned {
            Some((some, error)) => (some, Some(error)),
            None => outcome::take::split(self, output),
        };
        let result = if asked.takes_apart() {
            parts::take::result(self, ok, asked.owner.expect("a method"))
        } else {
            self.result(ok)
        };
        let result = result.map_err(|e| if ok.is_ref() { e } else { self.about_value(e) });
        let result = result.map_err(|Refusal { ty, why }| reasons::result(ty, &why))?;
        // The error may be written as `<T as FromStr>::Err`.
        let error = error.map(|e| generic::normalized(self.tcx, item, e));
        let message_type = error.and_then(|e| self.named_error(e));
        let error = error.map(|e| self.error_type(item, e)).transpose()?;
        let (is_future, is_turned) = (future_gives.is_some(), turned.is_some());
        Ok(Gives { is_future, output, ok, result, error, message_type, is_turned })
    }
}
