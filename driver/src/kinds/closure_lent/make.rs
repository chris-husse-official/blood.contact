//! The Rust closure for one that is lent. It borrows a mark in the wrapper's own frame.

use crate::kinds::closure::make::Body;
use crate::kinds::closure::{Closure, Kind};
use crate::wrappers::Argument;

pub fn argument(a: &str, closure: &Closure) -> Argument {
    let mut body = Body::new(closure);
    let declared = body.call(a, closure, format!("{a}_context"));
    let start = if closure.kind == Kind::Fn || closure.is_copied {
        format!("let _running = Running::new({a}_mark);")
    } else {
        format!("borrowed({a}_mark);")
    };
    Argument {
        declared,
        prepared: format!("let {a}_mark = &rt::cell::Cell::new(false);"),
        passed: body.closure(closure, &start),
        moves: false,
    }
}
