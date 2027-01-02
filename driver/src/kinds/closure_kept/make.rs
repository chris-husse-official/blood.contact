//! The Rust closure for one that Rust keeps. It owns the state.

use super::{Copies, Kept, pointed};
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
    let taken = format!("unsafe {{ Kept::take({a}_end, {a}_state) }}");
    if kept.pointer {
        let prepared = pointed::prepared(a, closure, &body, &taken);
        return Argument { declared, prepared, passed: format!("{}{a}_pointer{}", closure.passed.0, closure.passed.1), moves: false };
    }
    let takes_turns = closure.kind == Kind::FnMut && kept.copies != Copies::None;
    let start = match closure.kind {
        _ if takes_turns => format!("let {a}_kept = {a}_kept.turn();"),
        // The state of a `Fn` is only lent to it, so it may run any number of times at once.
        Kind::Fn | Kind::FnMut => format!("let {a}_kept = &{a}_kept;"),
        Kind::FnOnce => format!("let {a}_kept = {a}_kept.give();"),
    };
    let owned = if takes_turns { format!("Turns::new({taken})") } else { taken };
    let of = if takes_turns { "Turns" } else { "Kept" };
    let (owned, of) = match kept.copies {
        Copies::None => (owned, of.to_string()),
        Copies::Cloned => (format!("rt::sync::Arc::new({owned})"), format!("rt::sync::Arc<{of}>")),
        Copies::Copied => (format!("&*rt::boxed::Box::leak(rt::boxed::Box::new({owned}))"), format!("&'static {of}")),
    };
    let (made, passed) = body.closure(a, closure, &start, &[(format!("{a}_kept"), Some(of))]);
    let prepared = format!("let {a}_kept = {owned};{made}");
    Argument { declared, prepared, passed, moves: false }
}
