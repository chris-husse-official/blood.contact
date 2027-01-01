//! An `async` function in the view.

use super::shared::{SHARED, shared_symbols};
use crate::subset::{Crate, Function, Start};
use crate::view::{list, optional, string};

/// What a function that gives a future has more than others.
pub fn awaited(f: &Function) -> String {
    let awaited = f.awaited.as_ref().map(|awaited| {
        let start = awaited.start.as_ref().map(|Start { type_name, symbol, wait, lent, taken, .. }| {
            format!(
                r#"{{"type": {}, "symbol": {}, "wait": {}, "lent": {}, "taken": {}}}"#,
                string(type_name),
                string(symbol),
                string(wait),
                list(lent.iter().map(usize::to_string)),
                list(taken.iter().map(usize::to_string)),
            )
        });
        format!(r#", "async": {{"start": {}}}"#, optional(start))
    });
    awaited.unwrap_or_default()
}

/// What works for every operation that Blood has started.
pub fn shared(krate: &Crate) -> Option<String> {
    let start = |f: &Function| f.awaited.as_ref().is_some_and(|awaited| awaited.start.is_some());
    krate.functions.iter().any(start).then(|| {
        let symbols = shared_symbols(krate);
        let one = |(name, symbol): (&str, &String)| format!(r#""{name}": {}"#, string(symbol));
        let all: Vec<_> = SHARED.into_iter().zip(&symbols).map(one).collect();
        format!("{{{}}}", all.join(", "))
    })
}
