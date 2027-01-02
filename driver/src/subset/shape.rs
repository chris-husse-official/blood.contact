//! How a value crosses: the closed list of the kinds, and what each says about itself.

use super::{Definition, Nested};
use crate::erased::Parameter;
use crate::kinds::closure::Closure;
use crate::kinds::rows::Rows;
use crate::kinds::scalar::take::is_loose;

/// How a Rust type crosses.
#[derive(Clone)]
pub enum Shape {
    /// By its Rust name. `char` is one, too.
    Scalar(&'static str),
    /// `&str`
    Str,
    /// `&[T]`, `&mut [T]`. With `is_vec` it is a `&Vec<T>` of Blood's values, and a function gets one.
    Slice { mutable: bool, element: Box<Shape>, is_vec: bool },
    /// An owned `String`: a pointer, a length and a capacity
    String,
    /// The same for a `Vec` of these scalars
    Vec(&'static str),
    /// A `Cow` in a result, as the `String` or the `Vec` that it can be turned into
    Cow(Box<Shape>),
    /// An error of which only the text crosses, as a `String`
    Message { name: String, text: ErrorText },
    /// Crosses as words, field by field.
    Plain(Plain),
    /// Opaque: stays in storage that Blood owns; its address crosses.
    Object(Object),
    /// `&T`, `&mut T` of a plain value or an object
    Ref { mutable: bool, to: Box<Shape> },
    /// `&T` in a result, of what is plain or `Copy`: a copy of it crosses.
    Copied(Box<Shape>),
    /// A value of the type that Blood gives for this parameter: its words, see [`erased`]. A `&` of one that Rust
    /// lends is the address of these words. With `like` it need not be of that type, only like a value of it: see `like`
    /// of [`super`]. Then it is behind a `&`, as a parameter.
    Element { number: usize, name: String, like: bool },
    /// A `Vec` of such values. A slice of them is a [`Shape::Slice`]. Both are lists of Blood's own, which Rust cannot
    /// read where they are: see [`crate::kinds::exact`].
    Values { number: usize, name: String },
    /// A `Vec` of anything else that has such values in it, of pairs, say, or another collection of them. Each is copied word
    /// by word.
    Rows(Box<Rows>),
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

/// Where the text of an error comes from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ErrorText {
    Display,
    Debug,
    /// It has none, so this says which error it is.
    Name(String),
}

/// What is asked of each kind. No `_` here: a new kind has to say what it answers.
impl Shape {
    /// What is behind a `&mut`, which may be absent.
    pub fn changed(&self) -> Option<&Shape> {
        match self.optional().unwrap_or(self) {
            Shape::Ref { mutable: true, to } => Some(to),
            _ => None,
        }
    }

    /// The text or the `Vec` behind a `&mut`.
    pub fn changed_buffer(&self) -> Option<&Shape> {
        self.changed().filter(|to| matches!(to, Shape::Str | Shape::String | Shape::Vec(_)))
    }

    /// The data behind a `&mut`, which crosses as its words or as a stream, and comes back as such.
    pub fn changed_data(&self) -> Option<&Shape> {
        self.changed().filter(|to| matches!(to, Shape::Scalar(_) | Shape::Plain(_) | Shape::Nested(_)))
    }

    /// What crosses as a stream for such a parameter, if it does.
    pub fn sent_stream(&self) -> Option<&Nested> {
        match self.changed_data().unwrap_or(self) {
            Shape::Nested(nested) => Some(nested),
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
                | PlainKind::Never
                | PlainKind::Struct(_)
                | PlainKind::Enum(_)
                | PlainKind::Ordering
                | PlainKind::Bound
                | PlainKind::Outcome
                | PlainKind::Boxed
                | PlainKind::Range
                | PlainKind::RangeInclusive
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
        let Shape::Plain(Plain { kind: PlainKind::Option, variants, .. }) = self else { return None };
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

    /// Whether a part of it crosses as a stream.
    pub fn has_stream(&self) -> bool {
        match self {
            Shape::Nested(_) => true,
            Shape::Plain(plain) => plain.shapes().any(Shape::has_stream),
            // Only one that Rust changes.
            Shape::Ref { to, .. } => to.has_stream(),
            Shape::Scalar(_)
            | Shape::Str
            | Shape::Slice { .. }
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
        }
    }

    /// Every part of it that crosses as a stream.
    pub fn streams_mut(&mut self) -> Vec<&mut Nested> {
        match self {
            Shape::Nested(nested) => vec![nested],
            Shape::Plain(plain) => {
                let fields = plain.variants.iter_mut().flat_map(|v| &mut v.fields);
                fields.flat_map(|field| field.shape.streams_mut()).collect()
            }
            // Only one that Rust changes.
            Shape::Ref { to, .. } => to.streams_mut(),
            Shape::Scalar(_)
            | Shape::Str
            | Shape::Slice { .. }
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Definition(_)
            | Shape::Closure(_) => Vec::new(),
        }
    }

    /// Whether one of them is of a type that can hold itself.
    pub fn has_deep_stream(&self) -> bool {
        match self {
            Shape::Nested(nested) => nested.is_deep,
            Shape::Plain(plain) => plain.shapes().any(Shape::has_deep_stream),
            // Only one that Rust changes.
            Shape::Ref { to, .. } => to.has_deep_stream(),
            Shape::Scalar(_)
            | Shape::Str
            | Shape::Slice { .. }
            | Shape::String
            | Shape::Vec(_)
            | Shape::Cow(_)
            | Shape::Message { .. }
            | Shape::Object(_)
            | Shape::Copied(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_)
            | Shape::Value { .. }
            | Shape::Definition(_)
            | Shape::Closure(_) => false,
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

    /// The same for each part of a result.
    pub fn all_lent_mut(&self) -> Vec<&Object> {
        match self {
            Shape::Plain(plain) => plain.shapes().flat_map(Shape::all_lent_mut).collect(),
            _ => self.lent_mut().into_iter().collect(),
        }
    }

    /// Whether a tuple, an array, a `char` or a `Duration` is a part of such plain data. Blood does not lay them out as Rust does, so
    /// it cannot read a slice of them in place.
    pub fn has_loose_parts(&self) -> bool {
        match self {
            Shape::Scalar(name) => is_loose(name),
            Shape::Plain(plain) => match plain.kind {
                PlainKind::Tuple | PlainKind::Range | PlainKind::RangeInclusive | PlainKind::Array => true,
                PlainKind::Unit
                | PlainKind::Never
                | PlainKind::Struct(_)
                | PlainKind::Enum(_)
                | PlainKind::Option
                | PlainKind::Ordering
                | PlainKind::Bound
                | PlainKind::Outcome
                | PlainKind::Boxed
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

    /// Every type with type parameters that it is, holds or refers to, each with what stands for them. Those in data, too.
    pub fn generic_types(&self) -> Vec<(&str, &[String])> {
        let all = self.leaves().into_iter().flat_map(|shape| match shape {
            Shape::Object(object) if !object.of.is_empty() => vec![(object.name.as_str(), object.of.as_slice())],
            Shape::Nested(nested) => nested.data.generic_objects(),
            _ => Vec::new(),
        });
        all.collect()
    }

    /// The shapes in it that have no other in them.
    fn leaves(&self) -> Vec<&Shape> {
        match self {
            Shape::Ref { to, .. }
            | Shape::Copied(to)
            | Shape::Cow(to)
            | Shape::Slice { element: to, .. } => to.leaves(),
            Shape::Rows(rows) => rows.of.leaves(),
            Shape::Plain(plain) => plain.shapes().flat_map(Shape::leaves).collect(),
            Shape::Closure(closure) => {
                let gets = closure.parameters.iter().map(|given| &given.shape);
                gets.chain(closure.answers().map(|answer| &answer.shape)).flat_map(Shape::leaves).collect()
            }
            Shape::Object(_)
            | Shape::Scalar(_)
            | Shape::Str
            | Shape::String
            | Shape::Vec(_)
            | Shape::Message { .. }
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Value { .. }
            | Shape::Nested(_)
            | Shape::Definition(_) => vec![self],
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
            Shape::Ref { to, .. } | Shape::Copied(to) => to.owns_buffer(),
            Shape::Rows(rows) => rows.of.owns_buffer(),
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
            // A generic one moves as a whole, even if it only names the type, in a `PhantomData`.
            Shape::Plain(plain) => !plain.of.is_empty() || plain.shapes().any(Shape::holds_element),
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
            Shape::Rows(rows) => rows.of.is_given(),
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
                    | PlainKind::Never
                    | PlainKind::Option
                    | PlainKind::Ordering
                    | PlainKind::Bound
                    | PlainKind::Outcome
                    | PlainKind::Boxed
                    | PlainKind::Range
                    | PlainKind::RangeInclusive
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
    /// The type parameters of a struct or an enum that is generic, as the place calls them where it is used.
    pub of: Vec<String>,
    /// Whether its fields cannot be borrowed, as they have no alignment.
    pub is_packed: bool,
    /// One, except for an enum or `Option`.
    pub variants: Vec<Variant>,
}

impl Plain {
    /// What the fields of all variants hold.
    pub fn shapes(&self) -> impl Iterator<Item = &Shape> {
        self.variants.iter().flat_map(|v| &v.fields).map(|f| &f.shape)
    }

    /// What a tuple of one part holds.
    pub fn only_part(&self) -> Option<&Shape> {
        match (&self.kind, self.variants.first()?.fields.as_slice()) {
            (PlainKind::Tuple, [part]) => Some(&part.shape),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub enum PlainKind {
    Unit,
    /// `!`, of a function that does not return. Blood has nothing for it.
    Never,
    Struct(String),
    Enum(String),
    Option,
    /// `core::cmp::Ordering`
    Ordering,
    /// `core::ops::Bound` of plain data, or of a value of a type parameter
    Bound,
    /// A `Result` in which a value of a type parameter is. Any other is in a stream.
    Outcome,
    /// A `Box` with such a value in it, which Blood gets without the box.
    Boxed,
    /// `core::ops::Range`, of what a `Bound` may have. Blood has a tuple.
    Range,
    /// The same for `core::ops::RangeInclusive`, whose fields are private.
    RangeInclusive,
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

/// A plain value whose fields have positions, but no path.
pub fn plain_parts(kind: PlainKind, parts: Vec<Shape>) -> Shape {
    let field = |(i, shape): (usize, Shape)| Field { name: i.to_string(), ident: i.to_string(), shape };
    let fields = parts.into_iter().enumerate().map(field).collect();
    Shape::Plain(Plain { kind, of: Vec::new(), is_packed: false, variants: vec![Variant { name: String::new(), path: String::new(), fields }] })
}
