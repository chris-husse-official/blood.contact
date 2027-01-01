//! Values as `u64` words, the same on every target:
//!
//! - a scalar is one word, sign-extended or as its bits, and a `Duration` its nanoseconds; `&str` and `&[T]` are two, pointer and length;
//! - a plain struct is its fields in order;
//! - a tuple or a short array is its parts in order;
//! - an enum, an `Option` or a `Bound` is the number of the variant, then room for the largest one;
//! - an owned `String` or `Vec` is three: pointer, length and capacity of a buffer that Blood takes over. A `Cow`
//!   is turned into one;
//! - an error that is not plain is its text, as a `String`;
//! - an object is no word at all: it goes into its own slot;
//! - a value of Blood's own type is [`erased::WORDS`], of which Rust reads and writes as many as it has;
//! - a `Vec` of such values is three, like any other: it is a list of Blood's on both ways;
//! - a `Vec` of what has such values in it is three: the address of a block of words, how many rows there are, and the
//!   room of the block. Whoever gets it owns the block, one of `malloc`, and takes the rows out of it one by one;
//! - a `&` of such a value or of an object is one, its address. A `&` of what is plain or `Copy` crosses as a copy;
//! - data of any other size is the six words that say where its stream is (see [`crate::parcel`]).
//!
//! Of a result, the first word is returned and the others go to memory (see [`crate::wrappers`]).
//!
//! The functions here return Rust source.

use crate::erased;
use crate::parcel;
use crate::subset::{Plain, PlainKind, Shape, Variant};
use std::fmt::Write;

pub fn words(shape: &Shape) -> usize {
    match shape {
        Shape::Scalar(_) | Shape::Ref { .. } => 1,
        Shape::Slice { mutable, element } if *mutable || element.holds_element() => 3,
        Shape::Str | Shape::Slice { .. } => 2,
        Shape::String | Shape::Vec(_) | Shape::Message { .. } | Shape::Values { .. } | Shape::Rows(_) => 3,
        Shape::Object(_) => 0,
        Shape::Element { .. } => erased::WORDS,
        // The buffer with the words of the value, and its text.
        Shape::Value { .. } => 6,
        Shape::Nested(_) => parcel::WORDS,
        Shape::Definition(_) => unreachable!("no use of a type"),
        Shape::Closure(_) => unreachable!("only a parameter"),
        Shape::Copied(shape) | Shape::Cow(shape) => words(shape),
        Shape::Plain(plain) => {
            let fields = |v: &Variant| v.fields.iter().map(|f| words(&f.shape)).sum::<usize>();
            plain.is_tagged() as usize + plain.variants.iter().map(fields).max().unwrap_or(0)
        }
    }
}

/// Whether the first word says which variant it is.
pub fn is_tagged(shape: &Shape) -> bool {
    matches!(shape, Shape::Plain(plain) if plain.is_tagged())
}

impl Plain {
    fn is_tagged(&self) -> bool {
        matches!(self.kind, PlainKind::Enum(_) | PlainKind::Option | PlainKind::Ordering | PlainKind::Bound | PlainKind::Parts(_))
    }

    /// A variant as a pattern or an expression, with `field(i)` for its i-th field.
    fn source(&self, variant: &Variant, field: impl Fn(usize) -> String) -> String {
        let all: String = (0..variant.fields.len()).map(|i| field(i) + ", ").collect();
        match self.kind {
            PlainKind::Unit => return "()".into(),
            PlainKind::Tuple => return format!("({all})"),
            PlainKind::Array | PlainKind::Several => return format!("[{all}]"),
            _ => {}
        }
        let fields = variant.fields.iter().enumerate().map(|(i, f)| format!("{}: {}", f.ident, field(i)));
        format!("{} {{ {} }}", variant.path, fields.collect::<Vec<_>>().join(", "))
    }
}

/// Where each field of a variant starts, for a value whose words start at `at`.
fn field_offsets(plain: &Plain, variant: &Variant, at: usize) -> Vec<usize> {
    let first = at + plain.is_tagged() as usize;
    let after = |i: usize| variant.fields[..i].iter().map(|f| words(&f.shape)).sum::<usize>();
    (0..variant.fields.len()).map(|i| first + after(i)).collect()
}

/// Statement that stores word number `at` of a result.
fn put(at: usize, word: &str) -> String {
    match at {
        0 => format!("word = {word}; "),
        _ => format!("*out.add({at}) = {word}; "),
    }
}

/// Statements that move the value of the variable `value` into words from number `at` on (word 0 is the variable
/// `word`, the others are in `out`), and its objects into `slot0`, `slot1`, .. in the order of the type. `slots`
/// counts them.
///
/// None of them can panic after the first write, so a buffer or an object has one owner at any time: Rust, or
/// Blood after status 0 or 1. Only printing and dropping an error can panic, and it has no other parts.
pub fn encode(shape: &Shape, value: &str, at: usize, slots: &mut usize) -> String {
    let hand_over_at = |at: usize, buffer: &str| {
        let parts: String = (0..3).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
        format!("{{ let parts = hand_over({buffer}); {parts}}} ")
    };
    let hand_over = |buffer: &str| hand_over_at(at, buffer);
    match shape {
        Shape::Scalar("f32" | "f64") => put(at, &format!("{value}.to_bits() as u64")),
        Shape::Scalar("duration") => put(at, &format!("nanoseconds(&{value})")),
        Shape::Scalar(_) => put(at, &format!("{value} as u64")),
        // Where the first value is, how many there are, and how far apart.
        Shape::Slice { mutable: true, element } => {
            let first = match **element {
                Shape::Element { number, .. } => format!("<{} as Value>::address_mut(first)", erased::path(number)),
                _ => "rt::ptr::from_mut(first) as usize as u64".into(),
            };
            format!(
                "{{ let all = {value}; let step = rt::mem::size_of_val(all).checked_div(all.len()).unwrap_or(0); {}{}{}}} ",
                put(at + 1, "all.len() as u64"),
                put(at + 2, "step as u64"),
                put(at, &format!("all.first_mut().map_or(0, |first| {first})")),
            )
        }
        Shape::Slice { element, .. } if element.holds_element() => {
            let Shape::Element { number, .. } = **element else { unreachable!("a slice of values") };
            let ty = erased::path(number);
            put(at, &format!("{value}.first().map_or(0, |first| <{ty} as Value>::address(first))"))
                + &put(at + 1, &format!("{value}.len() as u64"))
                + &put(at + 2, &format!("rt::mem::size_of::<{ty}>() as u64"))
        }
        Shape::Str | Shape::Slice { .. } => {
            put(at, &format!("{value}.as_ptr() as usize as u64"))
                + &put(at + 1, &format!("{value}.len() as u64"))
        }
        Shape::String | Shape::Vec(_) => hand_over(&buffer(shape, value)),
        Shape::Cow(owned) => encode(owned, &format!("{value}.into_owned()"), at, slots),
        Shape::Message { has_display, .. } => {
            let format = if *has_display { "{e}" } else { "{e:?}" };
            hand_over(&format!("text_of({value}, |e| rt::format!(\"{format}\")).into_bytes()"))
        }
        Shape::Value { of, list, .. } => format!(
            "{{ let (words, text) = {}; {}{}}} ",
            match list {
                true => format!("serde_bridge::Blood::all_taken({value}, t{of})"),
                false => format!("{value}.taken(t{of})"),
            },
            hand_over_at(at, "words"),
            hand_over_at(at + 3, "text.into_bytes()")
        ),
        Shape::Object(_) => {
            *slots += 1;
            format!("slot{}.write({value}); ", *slots - 1)
        }
        Shape::Values { number, .. } => {
            let parts: String = (0..3).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
            format!("{{ let parts = <{}>::give_list({value}); {parts}}} ", erased::path(*number))
        }
        Shape::Rows(of) => {
            // The first word of the block is not used, so no word of a row is the `word` of a result.
            let row = encode(of, "value", 1, slots);
            format!(
                "{{ let all = {value}; let count = all.len(); let mut rows = rt::vec![0u64; 1 + count * {width}]; \
                 for (i, value) in all.into_iter().enumerate() \
                 {{ let out = rows.as_mut_ptr().add(i * {width}); {row}}} \
                 let parts = hand_over(rows); {}{}{}}} ",
                put(at, "parts[0]"),
                put(at + 1, "count as u64"),
                put(at + 2, "parts[2]"),
                width = words(of),
            )
        }
        Shape::Element { .. } if at == 0 => format!("word = {value}.give(out); "),
        Shape::Element { .. } => format!("{value}.give_all(out.add({at})); "),
        Shape::Ref { mutable: true, to } if matches!(**to, Shape::Element { .. }) => {
            put(at, &format!("{value}.address_mut()"))
        }
        Shape::Ref { mutable: false, to } if matches!(**to, Shape::Element { .. }) => {
            put(at, &format!("{value}.address()"))
        }
        Shape::Definition(_) => unreachable!("no use of a type"),
        Shape::Closure(_) => unreachable!("only a parameter"),
        Shape::Nested(nested) => {
            let rest: String = (1..parcel::WORDS).map(|k| put(at + k, &format!("parts[{k}]"))).collect();
            format!(
                "{{ let parts = stream::pack({value}, {}, &mut kept); {}{rest}}} ",
                parcel::stack_to_write(nested.is_deep),
                put(at, "parts[0]")
            )
        }
        Shape::Ref { mutable: true, .. } => put(at, &format!("rt::ptr::from_mut({value}) as usize as u64")),
        Shape::Ref { .. } => put(at, &format!("rt::ptr::from_ref({value}) as usize as u64")),
        // `value` is a `&`. So are the fields that a pattern finds behind it.
        Shape::Copied(copied) => match &**copied {
            Shape::Plain(plain) => {
                encode_plain(plain, value, at, slots, |f| Shape::Copied(Box::new(f.clone())))
            }
            copied => encode(copied, &format!("(*{value})"), at, slots),
        },
        Shape::Plain(plain) => encode_plain(plain, value, at, slots, Shape::clone),
    }
}

/// The `Vec` that Blood takes over for the `String` or the `Vec` `value`.
pub fn buffer(shape: &Shape, value: &str) -> String {
    match shape {
        Shape::String => format!("{value}.into_bytes()"),
        Shape::Vec("usize") => format!("widened({value}, |x| x as u64)"),
        Shape::Vec("isize") => format!("widened({value}, |x| x as i64)"),
        Shape::Vec(_) => value.into(),
        _ => unreachable!("owns no buffer"),
    }
}

/// `field` says how the variable that a pattern binds to a field crosses.
fn encode_plain(
    plain: &Plain,
    value: &str,
    at: usize,
    slots: &mut usize,
    field: impl Fn(&Shape) -> Shape,
) -> String {
    let mut arms = String::new();
    for (number, variant) in plain.variants.iter().enumerate() {
        let _ = write!(arms, "{} => {{ ", plain.source(variant, |i| format!("f{i}")));
        if plain.is_tagged() {
            arms += &put(at, &number.to_string());
        }
        for (i, offset) in field_offsets(plain, variant, at).into_iter().enumerate() {
            arms += &encode(&field(&variant.fields[i].shape), &format!("f{i}"), offset, slots);
        }
        arms += "} ";
    }
    // The crate may say that there are more to come, and then rustc wants to hear about them.
    if let PlainKind::Parts(_) = plain.kind {
        arms += "#[allow(unreachable_patterns)] _ => rt::unreachable!() ";
    }
    format!("match {value} {{ {arms}}} ")
}

/// An expression for the plain value whose words start at `at` in the array `words`. It returns from the wrapper,
/// as a panic does, if the words are no such value.
pub fn decode(shape: &Shape, words: &str, at: usize) -> String {
    match shape {
        Shape::Scalar(name) => decode_scalar(name, &format!("{words}[{at}]")),
        Shape::Element { number, .. } => element("take", *number, &format!("{words}.as_ptr().add({at})")),
        Shape::Values { number, .. } => element("take_list", *number, &format!("{words}.as_ptr().add({at})")),
        Shape::String => format!("rt::string::String::from_utf8_unchecked(given_list::<u8>({words}[{at}], {words}[{}]))", at + 1),
        Shape::Vec(of @ ("usize" | "isize")) => {
            let from = if *of == "usize" { "u64" } else { "i64" };
            format!("given_sized::<{of}, {from}>({words}[{at}], {words}[{}])", at + 1)
        }
        Shape::Vec(of) => format!("given_list::<{of}>({words}[{at}], {words}[{}])", at + 1),
        Shape::Rows(row) => format!(
            "{{ let (block, count) = ({words}[{at}], {words}[{}] as usize); let mut all = rt::vec::Vec::with_capacity(count); \
             for i in 0..count {{ let words = &*(block as usize as *const [u64; {}]).add(i); all.push({}); }} \
             end_block(block); all }}",
            at + 1,
            self::words(row),
            decode(row, "words", 0)
        ),
        Shape::Plain(plain) => {
            let source = |variant: &Variant| {
                let offsets = field_offsets(plain, variant, at);
                plain.source(variant, |i| decode(&variant.fields[i].shape, words, offsets[i]))
            };
            if !plain.is_tagged() {
                return source(&plain.variants[0]);
            }
            let arms =
                plain.variants.iter().enumerate().map(|(number, v)| format!("{number} => {}, ", source(v)));
            format!("match {words}[{at}] {{ {}_ => return PANICKED }}", arms.collect::<String>())
        }
        _ => unreachable!("only plain values are passed as words"),
    }
}

/// What an expression of [`decode`] does with words that are no value.
pub const REFUSED: &str = "return PANICKED";

/// An expression for the value of Blood whose words start at `from`.
pub fn element(how: &str, number: usize, from: &str) -> String {
    format!("<{}>::{how}(g{number}, {from})", erased::path(number))
}

fn decode_scalar(name: &str, word: &str) -> String {
    match name {
        "bool" => format!("{word} != 0"),
        "char" => format!(
            "match char::from_u32({word} as u32) \
             {{ rt::option::Option::Some(c) => c, rt::option::Option::None => return PANICKED }}"
        ),
        "duration" => format!("duration({word})"),
        "f32" => format!("f32::from_bits({word} as u32)"),
        "f64" => format!("f64::from_bits({word})"),
        "usize" => checked("usize", "u64", word),
        "isize" => checked("isize", "i64", &format!("{word} as i64")),
        _ => format!("{word} as {name}"),
    }
}

/// A 64-bit number as `usize` or `isize`, or status 2 if the target's pointers are too small for it.
pub fn checked(to: &str, from: &str, value: &str) -> String {
    format!(
        "match <{to} as rt::convert::TryFrom<{from}>>::try_from({value}) \
         {{ rt::result::Result::Ok(n) => n, rt::result::Result::Err(_) => return PANICKED }}"
    )
}
