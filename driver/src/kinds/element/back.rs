//! A function may give back one of the values that Blood has lent it: `fn larger<T: Ord>(a: &T, b: &T) -> &T`.
//!
//! Rust has copies of their bits, and these are gone after the call. So the wrapper compares where the result is with where
//! the copies are, and says which argument it is, and which value of a list. Blood then gives its caller the value that
//! it has itself, which is the same one and is borrowed like the argument. What is nowhere among them Rust has kept
//! somewhere else, for the lifetime in the signature, and it is lent like any other.
//!
//! Only a `&` of a value, or of several in a row, can be told so. Anything else that borrows from the copies is refused.

use crate::borrows::Source;
use crate::subset::{Function, Shape};

/// The number of the type parameter, if the argument lends values of one that the wrapper can tell again.
fn lent(argument: &Shape) -> Option<(usize, bool)> {
    match argument {
        Shape::Ref { mutable: false, to } => match **to {
            Shape::Element { number, like: false, .. } => Some((number, false)),
            _ => None,
        },
        Shape::Slice { mutable: false, element, .. } => match **element {
            Shape::Element { number, .. } => Some((number, true)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `part` of a result can be told if it borrows from the argument. It need not be of the same type parameter: then it
/// is none of these values, and only borrowed for as long.
pub fn can_be(part: &Shape, argument: &Shape) -> bool {
    match (lent(part), lent(argument)) {
        // One value is no list: Blood could not say where it is.
        (Some((_, are_many)), Some((_, is_list))) => is_list || !are_many,
        _ => false,
    }
}

/// Whether the result may be one of the values that the argument number `i` lends, if it borrows from `borrows`.
pub fn is_told(borrows: &[Vec<Source>], parameters: &[(String, Shape)], i: usize) -> bool {
    let from = |source: &Source| source.parameter == i && source.lifetime.is_none();
    borrows.iter().flatten().any(from) && lent(&parameters[i].1).is_some()
}

/// The statement behind the call after which `placed` tells them.
pub fn told(function: &Function) -> String {
    let all = (0..function.parameters.len()).filter(|i| is_told(&function.borrows, &function.parameters, *i)).map(|i| {
        let list = match lent(&function.parameters[i].1) {
            Some((_, true)) => format!("&a{i}[..]"),
            _ => format!("rt::slice::from_ref(&*a{i})"),
        };
        format!("among({i}, {list})")
    });
    let all: Vec<_> = all.collect();
    match &all[..] {
        [] => String::new(),
        all => format!("            let given = [{}];\n            let placed = |address| placed_among(address, &given);\n", all.join(", ")),
    }
}
