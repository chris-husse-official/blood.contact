//! Its code in the wrappers, and its part of the view.

use super::runtime::VALUE;
use crate::erased::{self, Parameter};
use crate::kinds::serde::runtime::BOUNDS;
use crate::subset::Function;
use crate::view::{list, string};
use std::fmt::Write;

/// The part of the wrappers that says what they do with a value, whichever type stands for its own.
pub fn source(uses_serde: bool) -> String {
    VALUE.replace("@SERDE@", if uses_serde { BOUNDS } else { "" })
}

/// The statements that say of which types the call may make values.
pub fn types(function: &Function) -> String {
    let mut body = String::new();
    // A future of such a function runs on this thread: none that makes a value can be started.
    for (p, _) in function.elements.iter().enumerate().filter(|(_, e)| e.is_made()) {
        let words = format!("<{} as Value>::WORDS", erased::path(p));
        let _ = writeln!(
            body,
            "            let _making{p} = unsafe {{ crate::__blood_any::expect::<{p}>(g{p}, {words}) }};"
        );
    }
    body
}

/// The type parameters that Blood gives, if there are some, and what each needs.
pub fn parameters_json(elements: &[Parameter]) -> String {
    let one = |p: &Parameter| {
        format!(
            r#"{{"name": {}, "needs": {}{}}}"#,
            string(&p.name),
            list(p.needs.iter().map(|need| string(need))),
            if p.is_exact { r#", "exact": true"# } else { "" }
        )
    };
    match elements {
        [] => String::new(),
        all => format!(r#", "elements": {}"#, list(all.iter().map(one))),
    }
}
