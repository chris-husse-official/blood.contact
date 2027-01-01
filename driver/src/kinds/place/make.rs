//! Its code in the wrappers, and its part of the view. As an argument, a `&mut` of a text or a list is here: Rust changes its own,
//! and Blood gets back what that is after the call.

use crate::encode::{buffer, put};
use crate::erased;
use crate::kinds::object::make as object;
use crate::subset::{Function, Shape};
use crate::wrappers::{Argument, argument as argument_of, lent};
use std::fmt::Write;

/// A `&mut` in a result: where the value is.
pub fn encode(to: &Shape, value: &str, at: usize) -> String {
    match to {
        Shape::Element { .. } => put(at, &format!("{value}.address_mut()")),
        Shape::Scalar(_)
        | Shape::Str
        | Shape::Slice { .. }
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Plain(_)
        | Shape::Object(_)
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Values { .. }
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => put(at, &format!("rt::ptr::from_mut({value}) as usize as u64")),
    }
}

/// A `&mut` slice in a result: where the first value is, how many there are, and how far apart.
pub fn encode_all(of: &Shape, value: &str, at: usize) -> String {
    let first = match *of {
        Shape::Element { number, .. } => format!("<{} as Value>::address_mut(first)", erased::path(number)),
        Shape::Scalar(_) | Shape::Plain(_) => "rt::ptr::from_mut(first) as usize as u64".into(),
        _ => unreachable!("refused as an element"),
    };
    format!(
        "{{ let all = {value}; let step = rt::mem::size_of_val(all).checked_div(all.len()).unwrap_or(0); {}{}{}}} ",
        put(at + 1, "all.len() as u64"),
        put(at + 2, "step as u64"),
        put(at, &format!("all.first_mut().map_or(0, |first| {first})")),
    )
}

pub fn argument(i: usize, to: &Shape) -> Argument {
    let a = format!("a{i}");
    match to {
        Shape::String | Shape::Vec(_) => {
            let Argument { declared, prepared, .. } = argument_of(i, to);
            Argument {
                declared: format!("{declared}, {a}_out: *mut [u64; 3]"),
                // A future takes what it uses, and the list has to be here afterwards.
                prepared: prepared.replacen("let ", "let mut ", 1) + &format!(" let {a}_at = &mut {a};"),
                passed: format!("{a}_at"),
                moves: false,
            }
        }
        // Rust has the list, and Blood gets what Rust makes of it.
        Shape::Values { .. } => {
            let Argument { prepared, .. } = argument_of(i, to);
            Argument {
                declared: format!("{a}: *mut u64"),
                prepared: prepared.replacen("let ", &format!("let {a}_out = {a}; let mut "), 1)
                    // Nothing is left there if the call panics.
                    + &format!(" unsafe {{ {a}_out.cast::<[u64; 3]>().write([0; 3]) }}; let {a}_at = &mut {a};"),
                passed: format!("{a}_at"),
                moves: true,
            }
        }
        Shape::Object(object) => object::argument_mut(&a, object),
        Shape::Scalar(_)
        | Shape::Str
        | Shape::Slice { .. }
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Plain(_)
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Element { .. }
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_)
        | Shape::Closure(_) => lent(i, to),
    }
}

/// `self` of a method on what Rust lent as `&mut`: a slot of Blood's that holds the address. Blood passes that as
/// `mut`, so its checker sees that the object changes.
pub fn lent_self(shape: &Shape) -> Argument {
    let Shape::Ref { mutable: true, to } = shape else { unreachable!("only a `&mut self` method has one") };
    let Shape::Object(object) = &**to else { unreachable!("only an object is lent as `&mut`") };
    Argument {
        declared: "a0: *mut u64".into(),
        prepared: format!("let a0 = unsafe {{ &mut *(a0.read() as usize as *mut {}) }};", object.path),
        passed: "a0".into(),
        moves: false,
    }
}

/// The statements that hand each text or list that the call may have changed back to Blood.
pub fn given_back(function: &Function) -> String {
    let parameters = function.parameters.iter().enumerate();
    let changed = parameters.clone().filter_map(|(i, (_, shape))| Some((i, shape.changed_buffer()?)));
    let lists = parameters.filter_map(|(i, (_, shape))| match shape {
        Shape::Ref { mutable: true, to } => match **to {
            Shape::Values { number, .. } => Some((i, number)),
            _ => None,
        },
        _ => None,
    });
    let lists = lists.fold(String::new(), |mut body, (i, number)| {
        let list = format!("<{}>::give_list(a{i})", erased::path(number));
        let _ = writeln!(body, "            unsafe {{ a{i}_out.cast::<[u64; 3]>().write({list}) }};");
        body
    });
    changed.fold(String::new(), |mut body, (i, shape)| {
        let buffer = buffer(shape, &format!("a{i}"));
        let _ = writeln!(body, "            unsafe {{ a{i}_out.write(hand_over({buffer})) }};");
        body
    }) + &lists
}
