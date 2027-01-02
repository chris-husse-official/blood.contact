//! A closure of Blood's in the view.

use super::{Answer, Closure, Given};
use crate::kinds::closure_kept::Kept;
use crate::view::{Own, list, optional, ref_to, string, type_use};

/// `take` and `put` name the helpers that move a value to Blood and to Rust.
pub fn json(Closure { kind, kept, parameters, result, error, .. }: &Closure, own: Own<'_>) -> String {
    let helper = |key: &str, symbol: Option<&String>| {
        symbol.map(|symbol| format!(r#", "{key}": {}"#, string(symbol))).unwrap_or_default()
    };
    let given = |Given { shape, changed, taken }: &Given| {
        let of = type_use(shape, own);
        let of = if changed.is_some() { ref_to(true, of) } else { of };
        let put = helper("put", changed.as_ref().map(|c| &c.symbol));
        format!(r#"{{"type": {of}{}{put}}}"#, helper("take", taken.as_ref()))
    };
    let answer = |Answer { shape, put, in_room }: &Answer| {
        let put = helper("put", put.as_ref().map(|p| &p.symbol));
        let room = if *in_room { r#", "room": true"# } else { "" };
        format!(r#"{{"type": {}{put}{room}}}"#, type_use(shape, own))
    };
    let kept = kept.map(|Kept { send, sync, .. }| format!(r#""kept": {{"send": {send}, "sync": {sync}}}, "#));
    format!(
        r#"{{"kind": "closure", "call": "{}", {}"params": {}, "result": {}, "error": {}}}"#,
        kind.name(),
        kept.unwrap_or_default(),
        list(parameters.iter().map(given)),
        answer(result),
        optional(error.as_ref().map(answer)),
    )
}
