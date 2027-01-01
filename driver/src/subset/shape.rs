//! How a value crosses: the closed list of the kinds, and what each says about itself.

use super::{Definition, Nested};
use crate::erased::Parameter;
use crate::kinds::closure::Closure;
use crate::kinds::scalar::take::is_loose;

/// How a Rust type crosses.
#[derive(Clone)]
pub enum Shape {
    /// By its Rust name. `char` is one, too.
    Scalar(&'static str),
    /// `&str`
    Str,
    /// `&[T]`, `&mut [T]`
    Slice { mutable: bool, element: Box<Shape> },
    /// An owned `String`: a pointer, a length and a capacity
    String,
    /// The same for a `Vec` of these scalars
    Vec(&'static str),
    /// A `Cow` in a result, as the `String` or the `Vec` that it can be turned into
    Cow(Box<Shape>),
    /// An error of which only the text crosses, as a `String`
    Message { name: String, has_display: bool },
    /// Crosses as words, field by field.
    Plain(Plain),
    /// Opaque: stays in storage that Blood owns; its address crosses.
    Object(Object),
    /// `&T`, `&mut T` of a plain value or an object
    Ref { mutable: bool, to: Box<Shape> },
    /// `&T` in a result, of what is plain or `Copy`: a copy of it crosses.
    Copied(Box<Shape>),
    /// A value of the type that Blood gives for this parameter: its words, see [`erased`]. A `&` of one that Rust
    /// lends is the address of these words.
    Element { number: usize, name: String },
    /// A `Vec` of such values. A slice of them is a [`Shape::Slice`]. Both are lists of Blood's own, which Rust cannot
    /// read where they are: see [`crate::kinds::exact`].
    Values { number: usize, name: String },
    /// A `Vec` of anything else that has such values in it: of pairs, say. Each is copied word by word.
    Rows(Box<Shape>),
    /// A value of the type that Blood gives for the function's type parameter with this number. As a parameter, `owned`
    /// says that the wrapper makes a copy. With `list` it is a `Vec` of them, or behind a `Ref` a slice.
    Value { of: usize, owned: bool, list: bool },
    /// Data of any size, as a stream. A parameter of this shape takes the value, a `&` to it or a slice.
    Nested(Nested),
    /// What a type that is data of any size consists of.
    Definition(Definition),
    /// A closure of Blood's, only as a parameter.
    Closure(Box<Closure>),
}

/// What is asked of each kind. No `_` here: a new kind has to say what it answers.
impl Shape {
    /// The `String` or the `Vec` behind a `&mut`.
    pub fn changed_buffer(&self) -> Option<&Shape> {
        match self {
            Shape::Ref { mutable: true, to } if matches!(**to, Shape::String | Shape::Vec(_)) => Some(to),
            _ => None,
        }
    }

    /// The opaque type in a result, if it has one. In a tuple there can be more: this is the first.
    pub fn opaque(&self) -> Option<&Object> {
        match self {
            Shape::Object(object) => Some(object),
            Shape::Copied(copied) => copied.opaque(),
            Shape::Plain(plain) => match plain.kind {
                PlainKind::Option | PlainKind::Tuple | PlainKind::Several | PlainKind::Parts(_) => {
                    plain.shapes().find_map(Shape::opaque)
                }
                // These are data, or hold a value of a type parameter.
                PlainKind::Unit
                | PlainKind::Struct(_)
                | PlainKind::Enum(_)
                | PlainKind::Ordering
                | PlainKind::Bound
                | PlainKind::Array => None,
            },
            // What it refers to stays in Rust.
            Shape::Ref { .. } | Shape::Slice { .. } | Shape::Cow(_) | Shape::Rows(_) => None,
            Shape::Scalar(_)
            | Shape::Str
            | Shape::String
            | Shape::Vec(_)
            | Shape::Message { .. }
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => None,
        }
    }

    /// What such an `Option` may hold, if that is an object or a borrow: `None` for plain data. As a parameter it
    /// crosses like the value alone, with a `bool` in front.
    pub fn optional(&self) -> Option<&Shape> {
        let Shape::Plain(Plain { kind: PlainKind::Option, variants }) = self else { return None };
        let some = &variants[1].fields[0].shape;
        match some {
            Shape::Str | Shape::Slice { .. } | Shape::Ref { .. } | Shape::Object(_) => Some(some),
            Shape::Scalar(_)
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Plain(_)
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => None,
        }
    }

    /// Whether it is a `&mut` slice, or has one in it.
    pub fn has_places(&self) -> bool {
        match self {
            Shape::Slice { mutable, .. } => *mutable,
            Shape::Plain(plain) => plain.shapes().any(Shape::has_places),
            Shape::Scalar(_)
            | Shape::Str
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// The object that such a result refers to as `&mut`. Blood calls its `&mut self` methods by where it is.
    pub fn lent_mut(&self) -> Option<&Object> {
        match (self, self.optional()) {
            (_, Some(some)) => some.lent_mut(),
            (Shape::Ref { mutable: true, to }, _) => match &**to {
                Shape::Object(object) => Some(object),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a tuple, an array, a `char` or a `Duration` is a part of such plain data. Blood does not lay them out as Rust does, so
    /// it cannot read a slice of them in place.
    pub fn has_loose_parts(&self) -> bool {
        match self {
            Shape::Scalar(name) => is_loose(name),
            Shape::Plain(plain) => match plain.kind {
                PlainKind::Tuple | PlainKind::Array => true,
                PlainKind::Unit
                | PlainKind::Struct(_)
                | PlainKind::Enum(_)
                | PlainKind::Option
                | PlainKind::Ordering
                | PlainKind::Bound
                | PlainKind::Several
                | PlainKind::Parts(_) => plain.shapes().any(Shape::has_loose_parts),
            },
            // No part of plain data that could stand in a slice.
            Shape::Str
            | Shape::Slice { .. }
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// Whether a value of a type that Blood gives is it or a part of it.
    pub fn has_value(&self) -> bool {
        match self {
            Shape::Value { .. } => true,
            Shape::Plain(plain) => plain.shapes().any(Shape::has_value),
            Shape::Ref { to, .. } | Shape::Copied(to) => to.has_value(),
            // Only a `Vec` or a slice of them has such a value in it, and that is a `Value` itself.
            Shape::Slice { .. } | Shape::Cow(_) | Shape::Rows(_) => false,
            Shape::Scalar(_)
            | Shape::Str
            | Shape::String
            | Shape::Vec(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// Every object that it is, holds or refers to.
    pub fn objects(&self) -> Vec<&Object> {
        match self {
            Shape::Object(object) => vec![object],
            Shape::Ref { to, .. }
            | Shape::Copied(to)
            | Shape::Cow(to)
            | Shape::Rows(to)
            | Shape::Slice { element: to, .. } => to.objects(),
            Shape::Plain(plain) => plain.shapes().flat_map(Shape::objects).collect(),
            Shape::Closure(closure) => {
                let gets = closure.parameters.iter().map(|given| &given.shape);
                gets.chain(closure.answers().map(|answer| &answer.shape)).flat_map(Shape::objects).collect()
            }
            Shape::Scalar(_)
            | Shape::Str
            | Shape::String
            | Shape::Vec(_)
            | Shape::Message { .. }
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_) => Vec::new(),
        }
    }

    /// Whether such a result is or holds a borrow.
    pub fn borrows(&self) -> bool {
        match self {
            Shape::Str | Shape::Slice { .. } | Shape::Ref { .. } | Shape::Copied(_) => true,
            Shape::Object(object) => object.lifetimes > 0,
            Shape::Plain(plain) => plain.shapes().any(Shape::borrows),
            Shape::Scalar(_)
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// Whether such a value may own a buffer that crosses as it is.
    pub fn owns_buffer(&self) -> bool {
        match self {
            Shape::String | Shape::Vec(_) | Shape::Cow(_) | Shape::Message { .. } => true,
            Shape::Plain(plain) => plain.shapes().any(Shape::owns_buffer),
            Shape::Ref { to, .. } | Shape::Copied(to) | Shape::Rows(to) => to.owns_buffer(),
            Shape::Scalar(_) | Shape::Str | Shape::Slice { .. } | Shape::Object(_) => false,
            Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Closure(_) => false,
        }
    }

    /// Whether such a value has one of Blood's in it, which exists once.
    pub fn holds_element(&self) -> bool {
        match self {
            Shape::Element { .. } | Shape::Values { .. } | Shape::Rows(_) => true,
            Shape::Plain(plain) => plain.shapes().any(Shape::holds_element),
            // It does not hold what it refers to.
            Shape::Slice { .. } | Shape::Ref { .. } | Shape::Copied(_) => false,
            Shape::Scalar(_)
            | Shape::Str
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// Whether Blood can move all parts of the value into words.
    pub fn is_given(&self) -> bool {
        match self {
            Shape::Scalar(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::String
            | Shape::Vec(_) => true,
            Shape::Rows(of) => of.is_given(),
            Shape::Plain(plain) => plain.shapes().all(Shape::is_given),
            Shape::Str
            | Shape::Slice { .. }
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// The name in Blood of a type that the crate defines.
    pub fn type_name(&self) -> Option<&str> {
        match self {
            Shape::Object(Object { name, .. })
            | Shape::Message { name, .. }
            | Shape::Definition(Definition { name, .. })
            | Shape::Plain(Plain { kind: PlainKind::Struct(name) | PlainKind::Enum(name), .. }) => Some(name),
            // These have a name of Blood's, or none. One of `Parts` is checked where it is made.
            Shape::Plain(Plain {
                kind:
                    PlainKind::Unit
                    | PlainKind::Option
                    | PlainKind::Ordering
                    | PlainKind::Bound
                    | PlainKind::Tuple
                    | PlainKind::Array
                    | PlainKind::Several
                    | PlainKind::Parts(_),
                ..
            }) => None,
            Shape::Scalar(_)
            | Shape::Str
            | Shape::Slice { .. }
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Ref { .. }
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Closure(_) => None,
        }
    }
}

#[derive(Clone)]
pub struct Plain {
    pub kind: PlainKind,
    /// One, except for an enum or `Option`.
    pub variants: Vec<Variant>,
}

impl Plain {
    /// What the fields of all variants hold.
    pub fn shapes(&self) -> impl Iterator<Item = &Shape> {
        self.variants.iter().flat_map(|v| &v.fields).map(|f| &f.shape)
    }
}

#[derive(Clone)]
pub enum PlainKind {
    Unit,
    Struct(String),
    Enum(String),
    Option,
    /// `core::cmp::Ordering`
    Ordering,
    /// `core::ops::Bound` of plain data, or of a value of a type parameter
    Bound,
    /// Its fields are the parts.
    Tuple,
    /// Short, with a field for each element.
    Array,
    /// An array of what is no data, as `[Option<&mut V>; 2]`. Blood has a tuple for it, its only element, or nothing.
    Several,
    /// What an enum that is an object consists of: its variants hold objects, borrows or values of Blood. It has a name of
    /// its own.
    Parts(String),
}

#[derive(Clone)]
pub struct Variant {
    pub name: String,
    /// As the wrappers write it: the variant's path, or the struct's.
    pub path: String,
    pub fields: Vec<Field>,
}

#[derive(Clone)]
pub struct Field {
    pub name: String,
    /// The name as Rust source, which differs for `r#type`.
    pub ident: String,
    pub shape: Shape,
}

#[derive(Clone)]
pub struct Object {
    pub name: String,
    /// As the wrappers write the type. A lifetime is `'static` there, because a wrapper is no place to check it:
    /// Blood does that, with what the view says about each function.
    pub path: String,
    pub size: u64,
    /// Blood's storage is aligned to a word, and to this if it is more.
    pub align: u64,
    /// How many lifetimes the type has. For each, Blood keeps what the value borrows from.
    pub lifetimes: usize,
    /// The wrapper that drops it. A `Copy` type has none: Blood keeps its bytes inline and copies them.
    pub drop_symbol: Option<String>,
    /// Whether the type is `Send`, and whether it is `Sync`, each for every lifetime.
    pub send: bool,
    pub sync: bool,
    /// The type parameters that Blood gives, and what stands for them where the type is used.
    pub elements: Vec<Parameter>,
    pub of: Vec<String>,
}

/// [`Shape::type_name`] for a list of types.
pub fn type_name(shape: &Shape) -> Option<String> {
    shape.type_name().map(String::from)
}

/// A plain value whose fields have positions, but no path.
pub fn plain_parts(kind: PlainKind, parts: Vec<Shape>) -> Shape {
    let field = |(i, shape): (usize, Shape)| Field { name: i.to_string(), ident: i.to_string(), shape };
    let fields = parts.into_iter().enumerate().map(field).collect();
    Shape::Plain(Plain { kind, variants: vec![Variant { name: String::new(), path: String::new(), fields }] })
}
