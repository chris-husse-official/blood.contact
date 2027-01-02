//! The free functions with a mark.

use super::function::Called;
use super::{Collector, Function, Skipped, constant};
use crate::marks::ExposedFunction;
use crate::reasons;
use crate::traits::Method;
use rustc_middle::ty;

impl<'tcx> Collector<'_, 'tcx> {
    /// Describes the function, or reports why it cannot cross. An import does without it then.
    pub fn free(&mut self, f: &ExposedFunction) -> Option<Function> {
        self.begin_free(f);
        let method = self.free_arguments(f);
        match method.and_then(|method| self.function(method, None, Called::Free(f))) {
            Ok(function) => Some(function),
            Err(why) if reasons::is_import() => {
                self.skipped.push(Skipped::new(f.name.to_string(), why));
                None
            }
            Err(why) => {
                let message = format!("cannot be exposed: {why}. Change the function, or remove its mark");
                self.error(f.span, &self.tcx.def_path_str(f.item), &message);
                None
            }
        }
    }

    /// The function with what stands for its type parameters. Those that are Blood's are the scope from here on.
    pub(super) fn free_arguments(&mut self, f: &ExposedFunction) -> Result<Method<'tcx>, String> {
        let (item, choice) = (f.item, self.choice_of(f));
        if constant::is_one(self.tcx, item) {
            self.scope = Vec::new();
            return Ok((item, ty::GenericArgs::identity_for_item(self.tcx, item)));
        }
        // Serde says itself what each type parameter is.
        if choice.is_empty() && self.asks_serde(item) {
            self.scope = Vec::new();
            return Ok((item, ty::GenericArgs::identity_for_item(self.tcx, item)));
        }
        let args = self.function_arguments(item, &choice);
        let args = args.map_err(|why| f.with.first().map_or(why, |with| self.why_not_with(with)));
        self.scope = args.as_ref().map_or(vec![], |args| self.parameters_of(f, args));
        Ok((item, args?))
    }
}
