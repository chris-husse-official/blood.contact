//! Its code in the wrappers, and its part of the view. One of plain data crosses like an enum, which is in `encode/fields.rs`.

use crate::subset::Shape;
use crate::wrappers::{Argument, argument as argument_of, in_registers};

/// One of an object or a borrow crosses like that alone, with a `bool` in front: see [`Shape::optional`].
pub fn argument(i: usize, some: &Shape) -> Argument {
    let a = format!("a{i}");
    // The value itself has to outlive the `if` that makes it.
    let (some, passed) = match some {
        Shape::Ref { to, .. } if in_registers(to).is_some() => (&**to, format!("{a}.as_ref()")),
        Shape::Slice { element, .. } if element.holds_element() => (some, format!("{a}.as_deref()")),
        some => (some, a.clone()),
    };
    let Argument { declared, prepared, moves, .. } = argument_of(i, some);
    Argument {
        declared: format!("{a}_some: bool, {declared}"),
        prepared: format!(
            "let {a} = if {a}_some {{ {prepared} rt::option::Option::Some({a}) }} \
             else {{ rt::option::Option::None }};"
        ),
        passed,
        moves,
    }
}

/// The type in the view.
pub fn json(of: String) -> String {
    format!(r#"{{"kind": "option", "of": {of}}}"#)
}
