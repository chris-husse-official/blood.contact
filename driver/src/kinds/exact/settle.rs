//! Where the numbers stand for themselves.

use crate::kinds::element::make as element;
use crate::marks::ExposedType;
use crate::erased::Parameter;
use crate::subset::{Crate, Function, Shape, Skipped};
use std::collections::HashSet;

/// Says of each type parameter whether the exact types stand for themselves there: in the containers that ask for them, and
/// wherever their values may go. That is what a function says that has the same `T` in several containers, and then all of
/// them need to have the values in the same way. A function without any container has them, too: a list of numbers is the
/// same one in both languages then.
///
/// The other containers do without. Each number multiplies the instances of all their methods, and these are what most of
/// the time goes to when the library is built.
pub fn settle(krate: &mut Crate, marked: &[ExposedType]) {
    let asks = marked.iter().filter(|t| t.is_exact);
    let seeds = asks.flat_map(|t| (0..t.elements.len()).map(|p| (t.name.to_string(), p))).collect();
    let has_some = !krate.exact.is_empty();
    spread(krate, marked, seeds, |element| &mut element.is_exact, |element| element.is_exact = has_some && !element.is_never_exact);
    // A number that is told apart from other types is a value as all others.
    let of_types = krate.types.iter_mut().filter_map(|shape| match shape {
        Shape::Object(object) => Some(&mut object.elements),
        _ => None,
    });
    for element in of_types.chain(krate.functions.iter_mut().map(|f| &mut f.elements)).flatten() {
        element.is_exact &= !element.is_apart;
    }
    let refusal = |f: &Function| {
        if f.parameters.iter().any(|(_, shape)| is_like_a_number(shape, &f.elements)) {
            return Some(LIKE_A_NUMBER);
        }
        f.elements.iter().any(|e| e.is_exact && e.is_never_exact).then_some(WITHOUT_TRAIT)
    };
    for f in krate.functions.extract_if(.., |f| refusal(f).is_some()) {
        krate.skipped.push(Skipped::new(item(&f), refusal(&f).expect("it is refused").into()));
    }
}

/// What a note calls the function.
pub fn item(f: &Function) -> String {
    f.owner.iter().chain([&f.name]).map(String::as_str).collect::<Vec<_>>().join("::")
}

/// Sets `flag` for every type parameter that has values in common with one that has it. Those of types are in `found`, with the
/// number of the parameter. `alone` is for the parameters of a function without any such type.
pub fn spread(
    krate: &mut Crate,
    marked: &[ExposedType],
    mut found: HashSet<(String, usize)>,
    flag: fn(&mut Parameter) -> &mut bool,
    alone: impl Fn(&mut Parameter),
) {
    let count = |name: &str| marked.iter().find(|t| t.name.as_str() == name).map_or(0, |t| t.elements.len());
    loop {
        let before = found.len();
        for f in &mut krate.functions {
            // The parameters of a method begin with those of its type, also if it has no `self`.
            let own = f.owner.iter().flat_map(|name| (0..count(name)).map(|p| (name.clone(), p, p)));
            let shapes = f.parameters.iter().map(|(_, shape)| shape).chain([&f.result]).chain(&f.error);
            let objects: Vec<_> = shapes.flat_map(Shape::generic_types).collect();
            // Which parameter of the function is which one of the type.
            let used = objects.iter().flat_map(|(name, of)| {
                of.iter().enumerate().map(|(p, of)| {
                    let own = f.elements.iter().position(|e| e.name == *of);
                    (name.to_string(), p, own.expect("a function has the parameters of its types"))
                })
            });
            let used: Vec<_> = used.chain(own).collect();
            if used.is_empty() {
                f.elements.iter_mut().for_each(&alone);
            }
            for (name, p, own) in &used {
                *flag(&mut f.elements[*own]) |= found.contains(&(name.clone(), *p));
            }
            found.extend(used.into_iter().filter(|u| *flag(&mut f.elements[u.2])).map(|(name, p, _)| (name, p)));
        }
        if found.len() == before {
            break;
        }
    }
    for shape in &mut krate.types {
        if let Shape::Object(object) = shape {
            for (p, element) in object.elements.iter_mut().enumerate() {
                *flag(element) = found.contains(&(object.name.clone(), p));
            }
        }
    }
}

const WITHOUT_TRAIT: &str = "it needs a trait that the crate implements for values of Blood, and the values can be numbers of \
                             Rust here, for `exact`";

const LIKE_A_NUMBER: &str = "it looks for what is only like a key, and the keys can be numbers of Rust here, for `exact`: these know \
                             nothing of Blood's types";

/// Whether the parameter is like a value that may be a number of Rust's.
fn is_like_a_number(shape: &Shape, elements: &[Parameter]) -> bool {
    element::like(shape).is_some_and(|number| elements[number].is_exact)
}
