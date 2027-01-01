//! A wrapper for every size that the values of type parameters can have: see [`crate::erased`].

use crate::erased::{self, Parameter};
use crate::subset::{Crate, Function, Shape};
use std::fmt::Write;

/// The same function for each size that the values of its type parameters can have, with what knows their types.
pub fn sized_function(
    symbol: &str,
    function: &Function,
    krate: &Crate,
    declared: &[String],
    body: &str,
) -> String {
    let is_needed = |p: &usize| {
        function.elements[*p].is_made() || function.parameters.iter().any(|(_, shape)| takes(shape, *p))
    };
    let mut all: Vec<_> =
        (0..function.elements.len()).filter(is_needed).map(|p| format!("g{p}: u64")).collect();
    all.extend_from_slice(declared);
    for_each_size(symbol, &function.elements, &krate.exact, &all, body)
}

/// Whether a value for the type parameter number `p` stands in the parameter.
pub fn takes(shape: &Shape, p: usize) -> bool {
    match shape {
        Shape::Element { number, .. } | Shape::Values { number, .. } => *number == p,
        Shape::Ref { to, .. } | Shape::Slice { element: to, .. } | Shape::Rows(to) => takes(to, p),
        Shape::Closure(closure) => closure.answers().any(|answer| takes(&answer.shape, p)),
        Shape::Plain(plain) => plain.variants.iter().flat_map(|v| &v.fields).any(|f| takes(&f.shape, p)),
        Shape::Scalar(_)
        | Shape::Str
        | Shape::String
        | Shape::Vec(_)
        | Shape::Cow(_)
        | Shape::Message { .. }
        | Shape::Object(_)
        | Shape::Copied(_)
        | Shape::Value { .. }
        | Shape::Nested(_)
        | Shape::Definition(_) => false,
    }
}

/// The same function for each size that a value of Blood can have: `V0`, `V1`, .. in the inner one are the types that
/// stand for the type parameters `elements`. `sizes` has a byte for each.
pub fn for_each_size(
    symbol: &str,
    elements: &[Parameter],
    exact: &[usize],
    declared: &[String],
    body: &str,
) -> String {
    let count = elements.len();
    let with = |text: &str, ty: &dyn Fn(usize) -> String| {
        (0..count).fold(text.to_string(), |text, p| text.replace(&erased::path(p), &ty(p)))
    };
    let declared = declared.join(", ");
    let outside = with(&declared, &|p| erased::path_of_size(erased::WORDS, p, &elements[p]));
    let inside = |text: &str| with(text, &|p| format!("V{p}"));
    let names: Vec<_> = (parameters(&declared).iter().filter_map(|p| p.split_once(": ")))
        .map(|(name, ty)| if inside(ty) == ty { name.to_string() } else { format!("{name}.cast()") })
        .collect();
    let names = names.join(", ");
    let mut arms = String::new();
    let is_exact: Vec<_> = elements.iter().map(|e| e.is_exact).collect();
    let all = erased::sizes(&is_exact, exact);
    for (i, sizes) in all.iter().enumerate() {
        let number = sizes.iter().rev().fold(0, |all, n| all << 8 | n);
        let pattern = if i + 1 == all.len() { "_".to_string() } else { number.to_string() };
        let list = sizes.iter().enumerate().map(|(p, size)| erased::path_of_size(*size, p, &elements[p]));
        let list = list.collect::<Vec<_>>().join(", ");
        writeln!(arms, "            {pattern} => sized::<{list}>({names}),").unwrap();
    }
    let copy = |e: &Parameter| if e.needs.contains("copy") { " + rt::marker::Copy" } else { "" };
    let types = elements.iter().enumerate().map(|(p, e)| format!("V{p}: Value{}", copy(e)));
    let types = types.collect::<Vec<_>>().join(", ");
    let (declared, body) = (inside(&declared), inside(body));
    format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {symbol}(sizes: u64, {outside}) -> Reply {{
        fn sized<{types}>({declared}) -> Reply {{
            guard(|| {{
{body}            }})
        }}
        match sizes {{
{arms}        }}
    }}
"
    )
}

/// The C parameters in a list of them, whose types can have commas, too. The type of a closure has an arrow.
fn parameters(declared: &str) -> Vec<&str> {
    let (mut found, mut depth, mut start) = (Vec::new(), 0, 0);
    for (i, c) in declared.char_indices() {
        match c {
            '>' if declared[..i].ends_with('-') => {}
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                found.push(declared[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    found.push(declared[start..].trim());
    found
}
