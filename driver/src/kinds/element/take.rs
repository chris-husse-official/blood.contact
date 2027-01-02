//! A value of a type parameter and a list of them. Both may be parameters and results, alone, in an `Option` and in a tuple. A
//! parameter can also be a `&` of a value and a `&mut` of a list; a result a `&` of both, and a `&mut` of a value.

use crate::subset::{Collector, Shape};

/// Why no struct and no map of data holds one.
pub const NO_DATA: &str = "is a value of Blood, which crosses alone, in an `Option`, a `Result`, a tuple, an array or a `Box`, and in a collection of those \
                           by value: next to data that is no list of these, it does not cross, and in a struct only as `pub type` with the type parameter";

/// A value of the parameter with this number.
pub fn data(c: &Collector<'_, '_>, number: usize) -> Option<Shape> {
    Some(Shape::Element { number, name: c.scope.get(number)?.to_string(), like: false })
}

/// A `Vec` of such values.
pub fn list(c: &Collector<'_, '_>, number: usize) -> Option<Shape> {
    Some(Shape::Values { number, name: c.scope.get(number)?.to_string() })
}

/// A `&Vec<T>`: a slice of the values. As a parameter, the wrapper has them as a `Vec`.
pub fn lent_list(number: usize, name: &str) -> Shape {
    let element = Box::new(Shape::Element { number, name: name.into(), like: false });
    Shape::Slice { mutable: false, element, is_vec: true }
}
