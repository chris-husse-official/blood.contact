//! Where types are told apart.

use crate::erased::Parameter;
use crate::kinds::exact::settle::{item, spread};
use crate::marks::ExposedType;
use crate::subset::{Crate, Shape, Skipped};
use std::collections::HashSet;

/// How many instances a function may have. The time to build the library grows with each.
const MOST_INSTANCES: usize = 1100;

/// Tells types apart in each container that has a value in common with a parameter that is `'static`: a value that goes from one
/// into the other is of one type in Rust.
pub fn settle(krate: &mut Crate, marked: &[ExposedType]) {
    let Some(count) = krate.apart else { return };
    let objects = krate.types.iter().filter_map(|shape| if let Shape::Object(object) = shape { Some(object) } else { None });
    let seeds: HashSet<_> = objects
        .flat_map(|object| object.elements.iter().enumerate().filter(|(_, e)| e.is_apart).map(|(p, _)| (object.name.clone(), p)))
        .collect();
    spread(krate, marked, seeds, |element| &mut element.is_apart, |_| {});
    let instances = |elements: &[Parameter]| elements.iter().filter(|e| e.is_apart).fold(1, |all: usize, _| all.saturating_mul(count));
    for f in krate.functions.extract_if(.., |f| instances(&f.elements) > MOST_INSTANCES) {
        let reason = format!(
            "its type parameters are told apart, which is {} instances, and {MOST_INSTANCES} is the most: ask for fewer types with \
             `blood::tells_types`, or expose a free function with fewer parameters",
            instances(&f.elements)
        );
        krate.skipped.push(Skipped::new(item(&f), reason));
    }
}
