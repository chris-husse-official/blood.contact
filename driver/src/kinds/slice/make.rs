//! Its code in the wrappers, and its part of the view. Lists that own their elements are here as well: a `Vec` of numbers, and
//! one of values of a type parameter.

use crate::encode::{hand_over, put, put_slice};
use crate::erased;
use crate::kinds::element::make as element;
use crate::kinds::object::listed;
use crate::subset::Shape;
use crate::view::{name_of, ref_to};
use crate::wrappers::{Argument, length};

/// Of a `Vec`.
pub const LIST_WORDS: usize = 3;

/// Of a slice: with the distance from one value to the next, if Blood has to know that.
pub fn words(mutable: bool, element: &Shape) -> usize {
    match element {
        Shape::Object(_) => listed::WORDS,
        _ if mutable || element.holds_element() => 3,
        _ => 2,
    }
}

/// One that Rust lends to be changed is a matter of [`crate::kinds::place`].
pub fn encode(of: &Shape, value: &str, at: usize) -> String {
    if let Shape::Object(_) = of {
        return listed::encode(value, at);
    }
    if !of.holds_element() {
        return put_slice(value, at);
    }
    let Shape::Element { number, .. } = *of else { unreachable!("a slice of values") };
    let ty = erased::path(number);
    put(at, &format!("placed(<{ty} as Value>::start({value}))"))
        + &put(at + 1, &format!("{value}.len() as u64"))
        + &put(at + 2, &format!("rt::mem::size_of::<{ty}>() as u64"))
}

pub fn encode_numbers(of: &str, value: &str, at: usize) -> String {
    hand_over(at, &buffer(of, value))
}

/// The `Vec` that Blood takes over for the `Vec` of numbers `value`.
pub fn buffer(of: &str, value: &str) -> String {
    match of {
        "usize" => format!("widened({value}, |x| x as u64)"),
        "isize" => format!("widened({value}, |x| x as i64)"),
        _ => value.into(),
    }
}

pub fn encode_values(number: usize, value: &str, at: usize) -> String {
    let parts: String = (0..3).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
    format!("{{ let parts = <{}>::give_list({value}); {parts}}} ", erased::path(number))
}

pub fn decode_numbers(of: &str, words: &str, at: usize) -> String {
    match of {
        "usize" | "isize" => {
            let from = if of == "usize" { "u64" } else { "i64" };
            format!("given_sized::<{of}, {from}>({words}[{at}], {words}[{}])", at + 1)
        }
        _ => format!("given_list::<{of}>({words}[{at}], {words}[{}])", at + 1),
    }
}

pub fn decode_values(number: usize, words: &str, at: usize) -> String {
    element::call("take_list", number, &format!("{words}.as_ptr().add({at})"))
}

pub fn argument(a: &str, mutable: bool, of: &Shape, is_vec: bool) -> Argument {
    if let Shape::Object(object) = of {
        return listed::argument(a, mutable, object);
    }
    let len = length(a);
    if of.holds_element() {
        let Shape::Element { number, .. } = *of else { unreachable!("refused as an element") };
        // What it is passed as is the type of the parameter itself: a trait's `_` is solved from it.
        let (how, mutable, passed) = match (mutable, is_vec) {
            (true, _) => ("change_list", "mut ", format!("&mut *{a}")),
            (false, true) => ("lend_list", "", format!("&*{a}")),
            (false, false) => ("lend_list", "", format!("&{a}[..]")),
        };
        // Blood has an address as a number of 64 bits, on every target.
        let list = element::call(how, number, &format!("{a} as usize as *const u64, {len}"));
        return Argument {
            prepared: format!("let {mutable}{a} = unsafe {{ {list} }};"),
            passed,
            ..Argument::new(a, format!("{a}: u64, {a}_len: u64"), String::new())
        };
    }
    let of = match of {
        Shape::Scalar(name) => name,
        Shape::Plain(plain) => plain.variants[0].path.as_str(),
        _ => unreachable!("refused as an element"),
    };
    let (pointer, make) = if mutable { ("*mut", "slice_mut") } else { ("*const", "slice") };
    Argument::new(a, format!("{a}: {pointer} {of}, {a}_len: u64"), format!("{make}({a}, {len})"))
}

pub fn argument_numbers(a: &str, of: &str) -> Argument {
    let (in_blood, copy) = match of {
        "usize" => ("u64", "sized::<usize, u64>"),
        "isize" => ("i64", "sized::<isize, i64>"),
        of => (of, "<[_]>::to_vec"),
    };
    let len = length(a);
    Argument::new(a, format!("{a}: *const {in_blood}, {a}_len: u64"), format!("{copy}(slice({a}, {len}))"))
}

pub fn argument_values(a: &str, number: usize) -> Argument {
    Argument {
        moves: true,
        ..Argument::new(a, format!("{a}: *const u64"), element::call("take_list", number, a))
    }
}

/// A slice in the view, of what `of` is there.
pub fn json(mutable: bool, element: &Shape, of: String) -> String {
    // Blood has no such slice in one piece, but a reference to each.
    let of = if let Shape::Object(_) = element { ref_to(false, of) } else { of };
    format!(r#"{{"kind": "slice", "mut": {mutable}, "of": {of}}}"#)
}

pub fn json_of_numbers(of: String) -> String {
    format!(r#"{{"kind": "vec", "of": {of}}}"#)
}

pub fn json_of_values(name: &str) -> String {
    format!(r#"{{"kind": "values", "name": {}}}"#, name_of(name))
}
