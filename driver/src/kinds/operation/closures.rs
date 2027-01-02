//! A closure that a call lends, in an operation: that goes on when the frame is gone in which the closure would be.
//!
//! So Blood gives a state and a function that captures nothing, as for a closure that Rust may keep. Nothing in the signature
//! says that it may leave the thread, so the operation stays there: see [`super::local`].

use crate::kinds::closure::lent::Lends;
use crate::kinds::closure::{Closure, Kind};
use crate::kinds::closure_kept::{Copies, Kept};
use crate::subset::{Function, Shape, Start};

/// Whether the operation can have it, or why not.
pub(super) fn check(name: &str, closure: &Closure) -> Result<(), String> {
    match closure.result.lends {
        None => Ok(()),
        Some(Lends::Arguments) if closure.kind == Kind::FnOnce && closure.copies == Copies::None => Ok(()),
        Some(_) => Err(format!(
            "`{name}` is a closure that gives a borrow, and the operation has its state: what that lends could be gone before"
        )),
    }
}

/// The function as it is started: the operation has the closures that a call lends.
pub(super) fn started(function: &Function, start: &Start) -> Function {
    let mut function = function.clone();
    for i in &start.kept {
        let Shape::Closure(closure) = &mut function.parameters[*i].1 else { unreachable!("it is one") };
        keep(closure);
    }
    function
}

pub(super) fn keep(closure: &mut Closure) {
    closure.kept = Some(Kept { copies: closure.copies, ..Kept::default() });
    // Each copy of a `FnOnce` would take the state.
    if closure.kind == Kind::FnOnce && closure.copies != Copies::None {
        closure.kind = Kind::Fn;
    }
}
