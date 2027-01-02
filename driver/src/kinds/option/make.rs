//! Its code in the wrappers, and its part of the view. One of plain data crosses like an enum, which is in `encode/fields.rs`.

use crate::kinds::object::make as object;
use crate::kinds::place::make as place;
use crate::subset::Shape;
use crate::wrappers::{Argument, argument as argument_of, in_registers};

/// One of an object or a borrow crosses like that alone, with a `bool` in front: see [`Shape::optional`].
pub fn argument(i: usize, some: &Shape) -> Argument {
    let a = format!("a{i}");
    // The value itself has to outlive the `if` that makes it.
    let (some, passed) = match some {
        Shape::Ref { mutable: true, to } if to.holds_element() && !matches!(**to, Shape::Values { .. }) => (some, format!("{a}.as_deref_mut()")),
        Shape::Ref { mutable: false, to } if to.holds_element() => (some, format!("{a}.as_deref()")),
        // A text and a list of it, which are a `String` and a `Vec` here.
        Shape::Ref { mutable: true, to } if place::is_part(to) => (some, format!("{a}.as_deref_mut()")),
        Shape::Ref { mutable: true, to } if !matches!(**to, Shape::Object(_)) => (some, format!("{a}.as_mut()")),
        Shape::Ref { mutable: false, to } if in_registers(to).is_some() => (&**to, format!("{a}.as_ref()")),
        Shape::Slice { element, .. } if matches!(**element, Shape::Object(_)) => (some, format!("{a}.as_deref()")),
        // There it is a `Vec`.
        Shape::Slice { element, .. } if element.holds_element() => (some, format!("{a}.as_ref().map(|all| &all[..])")),
        some => (some, a.clone()),
    };
    // What is changed is in a list of its own, or Blood says where it is.
    let (changes, passed) = match some {
        Shape::Ref { mutable: true, .. } if passed != a => ("mut ", passed),
        Shape::Slice { mutable: true, .. } if passed != a => ("mut ", format!("{a}.as_deref_mut()")),
        _ => ("", passed),
    };
    let Argument { declared, prepared, moves, .. } = match some.lent_mut() {
        // The bytes of one that is `Copy` are Blood's, which says where they are with a pointer.
        Some(object) if object.drop_symbol.is_some() => object::argument_at(&a, object),
        Some(_) => argument_of(i, some),
        None => argument_of(i, some),
    };
    // Where a list goes back to has to be known behind the `if`, too.
    let outside = match some.changed() {
        Some(Shape::Values { .. }) => format!("let {a}_out = {a}; "),
        _ => String::new(),
    };
    Argument {
        declared: format!("{a}_some: bool, {declared}"),
        prepared: format!(
            "{outside}let {changes}{a} = if {a}_some {{ {prepared} rt::option::Option::Some({a}) }} \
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
