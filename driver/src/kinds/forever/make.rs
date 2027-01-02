//! Its code in the wrappers. In the view it is what it is without the `'static`.

use crate::subset::Shape;
use crate::wrappers::Argument;

/// The `argument` number `i`, but what it leads to stays.
pub fn argument(i: usize, shape: &Shape, argument: Argument) -> Argument {
    let keep = if matches!(shape.optional().unwrap_or(shape), Shape::Str) { "text_for_ever" } else { "slice_for_ever" };
    let kept = if shape.optional().is_some() { format!("a{i}.map({keep})") } else { format!("{keep}(a{i})") };
    Argument { prepared: format!("{} let a{i} = {kept};", argument.prepared), ..argument }
}
