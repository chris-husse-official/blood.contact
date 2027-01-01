//! Where the numbers stand for themselves.

use crate::marks::ExposedType;
use crate::subset::{Crate, Shape};
use std::collections::HashSet;

/// Says of each type parameter whether the exact types stand for themselves there: in the containers that ask for them, and
/// wherever their values may go. That is what a function says that has the same `T` in several containers, and then all of
/// them need to have the values in the same way. A function without any container has them, too: a list of numbers is the
/// same one in both languages then.
///
/// The other containers do without. Each number multiplies the instances of all their methods, and these are what most of
/// the time goes to when the library is built.
pub fn settle(krate: &mut Crate, marked: &[ExposedType]) {
    let count = |name: &str| marked.iter().find(|t| t.name.as_str() == name).map_or(0, |t| t.elements.len());
    let asks = marked.iter().filter(|t| t.is_exact);
    let mut exact: HashSet<(String, usize)> =
        asks.flat_map(|t| (0..t.elements.len()).map(|p| (t.name.to_string(), p))).collect();
    loop {
        let before = exact.len();
        for f in &mut krate.functions {
            // The parameters of a method begin with those of its type, also if it has no `self`.
            let own = f.owner.iter().flat_map(|name| (0..count(name)).map(|p| (name.clone(), p, p)));
            let shapes = f.parameters.iter().map(|(_, shape)| shape).chain([&f.result]).chain(&f.error);
            let objects: Vec<_> = shapes.flat_map(Shape::objects).collect();
            // Which parameter of the function is which one of the type.
            let used = objects.iter().flat_map(|object| {
                object.of.iter().enumerate().map(|(p, of)| {
                    let own = f.elements.iter().position(|e| e.name == *of);
                    (object.name.clone(), p, own.expect("a function has the parameters of its types"))
                })
            });
            let used: Vec<_> = used.chain(own).collect();
            if used.is_empty() {
                f.elements.iter_mut().for_each(|e| e.is_exact = !krate.exact.is_empty());
            }
            for (name, p, own) in &used {
                f.elements[*own].is_exact |= exact.contains(&(name.clone(), *p));
            }
            exact.extend(used.into_iter().filter(|u| f.elements[u.2].is_exact).map(|(name, p, _)| (name, p)));
        }
        if exact.len() == before {
            break;
        }
    }
    for shape in &mut krate.types {
        if let Shape::Object(object) = shape {
            for (p, element) in object.elements.iter_mut().enumerate() {
                element.is_exact = exact.contains(&(object.name.clone(), p));
            }
        }
    }
}
