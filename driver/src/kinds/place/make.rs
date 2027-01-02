//! Its code in the wrappers, and its part of the view. As an argument, a `&mut` of a text or a list is here: Rust changes its own,
//! and Blood gets back what that is after the call.

use crate::encode::{buffer, encode as encode_any, put, words};
use crate::erased;
use crate::kinds::element::make as element;
use crate::kinds::object::{listed, make as object};
use crate::subset::{Function, Nested, Passed, Shape};
use crate::wrappers::{Argument, argument as argument_of, in_words, lent};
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
        Shape::Object(_) => return listed::encode_mut(value, at),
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

/// Whether Rust changes all that is in a text or a list, and not how long it is.
pub fn is_part(to: &Shape) -> bool {
    matches!(to, Shape::Str | Shape::Nested(Nested { passed: Passed::AsSlice, .. }))
}

/// What leads from the variable to what the function takes a `&mut` of.
fn all_of(to: &Shape) -> &'static str {
    if is_part(to) { "[..]" } else { "" }
}

pub fn argument(i: usize, to: &Shape) -> Argument {
    let a = format!("a{i}");
    match to {
        Shape::Str | Shape::String | Shape::Vec(_) => {
            // Of a `&mut str`, too, Rust has a `String`.
            let Argument { declared, prepared, .. } = argument_of(i, if let Shape::Str = to { &Shape::String } else { to });
            Argument {
                declared: format!("{declared}, {a}_out: *mut [u64; 3]"),
                // A future takes what it uses, and the list has to be here afterwards.
                prepared: prepared.replacen("let ", "let mut ", 1) + &format!(" let {a}_at = &mut {a}{};", all_of(to)),
                passed: format!("{a}_at"),
                moves: false,
            }
        }
        // The same for data, as its words or as what says where its stream is.
        Shape::Scalar(_) | Shape::Plain(_) | Shape::Nested(_) => {
            let Argument { declared, prepared, moves, .. } = match to {
                Shape::Nested(_) => argument_of(i, to),
                // A number, too, crosses as a word behind a borrow.
                _ => {
                    let (declared, prepared) = in_words(&a, to);
                    Argument::new(&a, declared, prepared)
                }
            };
            let declared = [declared, format!("{a}_out: *mut [u64; {}]", words(to))];
            Argument {
                declared: declared.into_iter().filter(|some| !some.is_empty()).collect::<Vec<_>>().join(", "),
                prepared: prepared.replacen("let ", "let mut ", 1) + &format!(" let {a}_at = &mut {a}{};", all_of(to)),
                passed: format!("{a}_at"),
                moves,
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
        Shape::Element { number, .. } => element::argument_changed(&a, *number),
        Shape::Slice { .. }
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Ref { .. }
        | Shape::Copied(_)
        | Shape::Rows(_)
        | Shape::Value { .. }
        | Shape::Definition(_)
        | Shape::Closure(_) => lent(i, to),
    }
}

/// A `&mut` of an object that may be one that Rust has lent, so that Blood only knows where it is.
pub fn argument_at(i: usize, shape: &Shape) -> Argument {
    match shape.lent_mut() {
        Some(object) if shape.optional().is_none() => object::argument_at(&format!("a{i}"), object),
        _ => argument_of(i, shape),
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

/// The statements that hand all data that the call may have changed back to Blood: what can still fail comes last.
pub fn given_back(function: &Function) -> String {
    let (mut buffers, mut lists, mut data) = (String::new(), String::new(), String::new());
    for (i, (_, shape)) in function.parameters.iter().enumerate() {
        let Some(to) = shape.changed() else { continue };
        let a = format!("a{i}");
        let (all, back) = match to {
            Shape::Str | Shape::String | Shape::Vec(_) => {
                let owned = if let Shape::Str = to { &Shape::String } else { to };
                (&mut buffers, format!("{a}_out.write(hand_over({}))", buffer(owned, &a)))
            }
            Shape::Values { number, .. } => {
                (&mut lists, format!("{a}_out.cast::<[u64; 3]>().write(<{}>::give_list({a}))", erased::path(*number)))
            }
            Shape::Scalar(_) | Shape::Plain(_) | Shape::Nested(_) => {
                let encoded = encode_any(to, &a, 0, &mut 0);
                (&mut data, format!("let out = {a}_out.cast::<u64>(); let mut word = 0; {encoded}out.write(word)"))
            }
            // Blood has the object itself, and gives no other.
            _ => continue,
        };
        let back = format!("unsafe {{ {back}; }}");
        let back = match shape.optional() {
            Some(_) => format!("if let rt::option::Option::Some({a}) = {a} {{ {back} }}"),
            None => back,
        };
        let _ = writeln!(all, "            {back}");
    }
    buffers + &lists + &data
}
