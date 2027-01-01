//! The Rust closure for one that Rust keeps. It owns the state.

use super::Kept;
use crate::kinds::closure::make::Body;
use crate::kinds::closure::{Closure, Kind};
use crate::wrappers::Argument;
use std::fmt::Write;

pub fn argument(a: &str, closure: &Closure, kept: Kept) -> Argument {
    let mut body = Body::new(closure);
    let place = if closure.kind == Kind::FnMut { "place_to_change" } else { "place" };
    body.passed.push(format!("{a}_kept.{place}()"));
    // It captures nothing, and what it gets for that is the thread's that passes it.
    let mut declared = body.call(a, closure, "rt::ptr::null_mut()".into());
    let _ = write!(
        declared,
        ", {a}_end: extern \"C\" fn(u64, *mut rt::ffi::c_void), _{a}_end_context: *mut rt::ffi::c_void, \
         {a}_state: *const u64"
    );
    if closure.kind == Kind::FnMut {
        let _ = writeln!(body.source, "if reply.status == 0 {{ {a}_kept.is_lost.set(true); }}");
    }
    let start = match closure.kind {
        // The state of a `Fn` is only lent to it, so it may run any number of times at once.
        Kind::Fn | Kind::FnMut => format!("let {a}_kept = &{a}_kept;"),
        Kind::FnOnce => format!("let {a}_kept = {a}_kept.give();"),
    };
    let taken = format!("unsafe {{ Kept::take({a}_end, {a}_state) }}");
    let prepared = if kept.clone {
        format!("let {a}_kept = rt::sync::Arc::new({taken});")
    } else {
        format!("let {a}_kept = {taken};")
    };
    Argument { declared, prepared, passed: body.closure(closure, &start), moves: false }
}
