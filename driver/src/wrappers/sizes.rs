//! A wrapper for every size that the values of type parameters can have: see [`crate::erased`].

use crate::erased::{self, Parameter};
use crate::kinds::{apart, apart::make as apart_types, element::make as element};
use crate::subset::{Crate, Function, Shape};
use std::fmt::Write;

/// What a function inside of such a one writes to declare the type parameter number `p` once more, and to pass its own.
/// Only the one around it knows whether that is a size or a type.
pub fn inner_declared(p: usize) -> String {
    format!("@DECLARED{p}@")
}
pub fn inner_passed(p: usize) -> String {
    format!("@PASSED{p}@")
}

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
    let like = function.parameters.iter().find_map(|(_, shape)| element::like(shape));
    sized(symbol, &function.elements, krate, &all, body, like)
}

/// Whether a value for the type parameter number `p` stands in the parameter.
pub fn takes(shape: &Shape, p: usize) -> bool {
    match shape {
        // Its glue is another one, which comes with it.
        Shape::Element { like: true, .. } => false,
        Shape::Element { number, .. } | Shape::Values { number, .. } => *number == p,
        Shape::Ref { to, .. } | Shape::Slice { element: to, .. } => takes(to, p),
        Shape::Rows(rows) => takes(&rows.of, p),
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

/// The same function for each size that a value of Blood can have. The inner one has the size `N0`, `N1`, .. of each of the
/// type parameters `elements`, or its type `V0`, `V1`, .. where that can be a number of Rust's as well. `sizes` has a byte
/// for each. Where types are told apart it is the number of the type: `P0`, `P1`, ..
pub fn for_each_size(
    symbol: &str,
    elements: &[Parameter],
    krate: &Crate,
    declared: &[String],
    body: &str,
) -> String {
    sized(symbol, elements, krate, declared, body, None)
}

/// The same. The values of the type parameter number `like`, if there is one, are looked for by what is only like them.
fn sized(
    symbol: &str,
    elements: &[Parameter],
    krate: &Crate,
    declared: &[String],
    body: &str,
    like: Option<usize>,
) -> String {
    let count = elements.len();
    let with = |text: &str, ty: &dyn Fn(usize) -> String| {
        (0..count).fold(text.to_string(), |text, p| text.replace(&erased::path(p), &ty(p)))
    };
    let declared = declared.join(", ");
    let outside = with(&declared, &|p| erased::path_of_size(erased::WORDS, p, &elements[p]));
    // By its own name it has all that the crate has an `impl` of for values of Blood.
    let inside = |text: &str| {
        with(text, &|p| match &elements[p] {
            element if element.is_apart => apart_types::path_of_any(p, element),
            element if element.is_exact => format!("V{p}"),
            element => erased::path_of_any_size(p, element),
        })
    };
    let is_sized = |ty: &str| (0..count).any(|p| ty.contains(&erased::path(p)));
    let names: Vec<_> = (parameters(&declared).iter().filter_map(|p| p.split_once(": ")))
        .map(|(name, ty)| if is_sized(ty) { format!("{name}.cast()") } else { name.to_string() })
        .collect();
    let names = names.join(", ");
    let mut arms = String::new();
    let choices: Vec<Vec<usize>> = elements
        .iter()
        .map(|e| match (krate.apart, e.is_exact) {
            (Some(count), _) if e.is_apart => (0..count).collect(),
            (_, true) => [&krate.exact[..], &erased::SIZES].concat(),
            _ => erased::SIZES.to_vec(),
        })
        .collect();
    let all = erased::choices(&choices);
    for (i, sizes) in all.iter().enumerate() {
        let number = sizes.iter().rev().fold(0, |all, n| all << 8 | n);
        let pattern = if i + 1 == all.len() { "_".to_string() } else { number.to_string() };
        let list = sizes.iter().enumerate().map(|(p, size)| match &elements[p] {
            element if element.is_apart => (apart::FIRST + size).to_string(),
            element if element.is_exact => erased::path_of_size(*size, p, element),
            _ => size.to_string(),
        });
        let list = list.collect::<Vec<_>>().join(", ");
        writeln!(arms, "            {pattern} => sized::<{list}>({names}),").unwrap();
    }
    let copy = |e: &Parameter| if e.needs.contains("copy") { " + rt::marker::Copy" } else { "" };
    let letter = |p: usize| match &elements[p] {
        e if e.is_apart => "P",
        e if e.is_exact => "V",
        _ => "N",
    };
    let parameter = |p: usize, more: &str| match letter(p) {
        "V" => format!("V{p}: Value{}{more}", copy(&elements[p])),
        size => format!("const {size}{p}: usize"),
    };
    let types = (0..count).map(|p| match like {
        Some(like) if like == p => parameter(p, &format!(" + rt::borrow::Borrow<{}>", erased::path_of_asked())),
        _ => parameter(p, ""),
    });
    let types = types.collect::<Vec<_>>().join(", ");
    let body = (0..count).fold(body.to_string(), |body, p| {
        body.replace(&inner_declared(p), &parameter(p, "")).replace(&inner_passed(p), &format!("{}{p}", letter(p)))
    });
    let (declared, body) = (inside(&declared), inside(&body));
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
