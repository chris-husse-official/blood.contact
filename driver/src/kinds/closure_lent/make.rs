//! The Rust closure for one that is lent. It borrows a mark in the wrapper's own frame.

use crate::kinds::closure::make::Body;
use crate::kinds::closure::{Closure, Kind};
use crate::kinds::closure_kept::Copies;
use crate::wrappers::Argument;

pub fn argument(a: &str, closure: &Closure) -> Argument {
    let mut body = Body::new(closure);
    let declared = body.call(a, closure, format!("{a}_context"));
    let start = if closure.kind == Kind::Fn || closure.copies != Copies::None {
        format!("let _running = Running::new({a}_mark);")
    } else {
        format!("borrowed({a}_mark);")
    };
    let captured = [(format!("{a}_context"), None), (format!("{a}_mark"), None)];
    let (made, passed) = body.closure(a, closure, &start, &captured);
    Argument {
        declared,
        prepared: format!("let {a}_mark = &rt::cell::Cell::new(false);{made}"),
        passed,
        moves: false,
    }
}
