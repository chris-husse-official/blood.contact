//! A closure of Blood's in the view.

use super::lent::Lends;
use super::{Answer, Closure, Given};
use crate::kinds::closure_kept::Kept;
use crate::view::{Own, list, optional, ref_to, string, type_use};

/// `take` and `put` name the helpers that move a value to Blood and to Rust.
pub fn json(Closure { kind, kept, parameters, result, error, is_optional, .. }: &Closure, own: Own<'_>) -> String {
    let helper = |key: &str, symbol: Option<&String>| {
        symbol.map(|symbol| format!(r#", "{key}": {}"#, string(symbol))).unwrap_or_default()
    };
    let given = |Given { shape, changed, taken, .. }: &Given| {
        let of = type_use(shape, own);
        let of = if changed.is_some() { ref_to(true, of) } else { of };
        let put = helper("put", changed.as_ref().map(|c| &c.symbol));
        let take = match taken.as_slice() {
            [] => String::new(),
            all => format!(r#", "take": {}"#, list(all.iter().map(|symbol| string(symbol)))),
        };
        format!(r#"{{"type": {of}{take}{put}}}"#)
    };
    let answer = |Answer { shape, put, in_room, lends }: &Answer| {
        let lends = match lends {
            None => "",
            Some(Lends::Arguments) => r#", "lends": "arguments""#,
            Some(Lends::Static) => r#", "lends": "static""#,
        };
        let put = helper("put", put.as_ref().map(|p| &p.symbol));
        let room = if *in_room { r#", "room": true"# } else { "" };
        format!(r#"{{"type": {}{put}{room}{lends}}}"#, type_use(shape, own))
    };
    let kept = kept.map(|Kept { send, sync, pointer, .. }| {
        let pointer = if pointer { r#", "pointer": true"# } else { "" };
        format!(r#""kept": {{"send": {send}, "sync": {sync}{pointer}}}, "#)
    });
    format!(
        r#"{{"kind": "closure", "call": "{}", {}{}"params": {}, "result": {}, "error": {}}}"#,
        kind.name(),
        kept.unwrap_or_default(),
        if *is_optional { r#""optional": true, "# } else { "" },
        list(parameters.iter().map(given)),
        answer(result),
        optional(error.as_ref().map(answer)),
    )
}
