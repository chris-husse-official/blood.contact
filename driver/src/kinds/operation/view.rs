//! An `async` function in the view.

use super::closures;
use super::shared::{SHARED, shared_symbols};
use crate::subset::{Crate, Function, Shape, Start};
use crate::view::{Own, list, name_of, optional, string, type_use};

/// What a function that gives a future has more than others.
pub fn awaited(f: &Function, own: Own<'_>) -> String {
    let awaited = f.awaited.as_ref().map(|awaited| {
        let start = awaited.start.as_ref().map(|Start { type_name, symbol, wait, lent, taken, local, kept, .. }| {
            format!(
                r#"{{"type": {}, "symbol": {}, "wait": {}, "lent": {}, "taken": {}, "local": {local}, "kept": {}}}"#,
                name_of(type_name),
                string(symbol),
                string(wait),
                list(lent.iter().map(usize::to_string)),
                list(taken.iter().map(usize::to_string)),
                list(kept.iter().map(|i| closure(f, *i, own))),
            )
        });
        format!(r#", "async": {{"start": {}}}"#, optional(start))
    });
    awaited.unwrap_or_default()
}

/// A closure that a call lends, as the operation has it.
fn closure(f: &Function, i: usize, own: Own<'_>) -> String {
    let Shape::Closure(mut closure) = f.parameters[i].1.clone() else { unreachable!("it is one") };
    closures::keep(&mut closure);
    format!(r#"{{"param": {i}, "type": {}}}"#, type_use(&Shape::Closure(closure), own))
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
