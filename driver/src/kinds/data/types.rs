//! What a type that is data is made of, and what is known of all of them.

use crate::kinds::object::streamed::Form;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::Ty;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// A type that is data, where it is used.
#[derive(Clone, PartialEq)]
pub enum Data {
    Unit,
    /// By its Rust name; `char` is one, too.
    Scalar(&'static str),
    String,
    /// A text of the system: see [`crate::kinds::os_text`].
    OsPath,
    /// `flat` if the elements cross as one block, as Rust has them in memory.
    List {
        of: Box<Data>,
        flat: bool,
    },
    Boxed(Box<Data>),
    /// `core::cmp::Ordering`
    Ordering,
    /// `core::ops::Bound`
    Bound(Box<Data>),
    Option(Box<Data>),
    Result(Box<Data>, Box<Data>),
    Tuple(Vec<Data>),
    Array(Box<Data>, u64),
    /// An array that Blood has as a list, which alone it can look up: see [`super::maps::as_key`].
    Listed(Box<Data>, u64),
    /// `sorted` if it is a `BTreeMap`. Blood gets the entries in the order in which Rust goes through them.
    Map {
        key: Box<Data>,
        value: Box<Data>,
        sorted: bool,
    },
    Set {
        of: Box<Data>,
        sorted: bool,
    },
    /// One of the [`Definition`]s.
    Named(String),
    /// An object of this name and size. `moves` if it has one owner, and is no `Copy`: see [`crate::kinds::object::streamed`].
    /// `of` are the type parameters of the function that stand for its own.
    Object { name: String, of: Vec<String>, size: u64, moves: bool },
}

impl Data {
    /// Whether it is a text and nothing else, in a box perhaps.
    pub fn is_text(&self) -> bool {
        match self {
            Data::String => true,
            Data::Boxed(of) => of.is_text(),
            _ => false,
        }
    }

    /// Whether it is made of numbers and the like alone, so that a copy costs no more than to read it.
    pub fn is_fixed(&self) -> bool {
        match self {
            Data::Unit | Data::Scalar(_) | Data::Ordering => true,
            Data::Option(of) | Data::Bound(of) | Data::Array(of, _) => of.is_fixed(),
            Data::Result(one, other) => one.is_fixed() && other.is_fixed(),
            Data::Tuple(parts) => parts.iter().all(Data::is_fixed),
            Data::String
            | Data::OsPath
            | Data::List { .. }
            | Data::Listed(..)
            | Data::Boxed(_)
            | Data::Map { .. }
            | Data::Set { .. }
            | Data::Named(_)
            | Data::Object { .. } => false,
        }
    }

    /// Whether an object is in it, outside of any struct or enum: no such type has one in a field.
    pub fn has_object(&self) -> bool {
        match self {
            Data::Object { .. } => true,
            Data::List { of, .. } | Data::Boxed(of) | Data::Option(of) | Data::Bound(of) | Data::Array(of, _) | Data::Listed(of, _) | Data::Set { of, .. } => {
                of.has_object()
            }
            Data::Result(one, other) | Data::Map { key: one, value: other, .. } => {
                one.has_object() || other.has_object()
            }
            Data::Tuple(parts) => parts.iter().any(Data::has_object),
            Data::Unit | Data::Scalar(_) | Data::Ordering | Data::String | Data::OsPath | Data::Named(_) => false,
        }
    }

    /// The objects in it that have type parameters, each with what stands for them: see [`Self::has_object`].
    pub fn generic_objects(&self) -> Vec<(&str, &[String])> {
        match self {
            Data::Object { name, of, .. } if !of.is_empty() => vec![(name, of)],
            Data::List { of, .. } | Data::Boxed(of) | Data::Option(of) | Data::Bound(of) | Data::Array(of, _) | Data::Listed(of, _) | Data::Set { of, .. } => {
                of.generic_objects()
            }
            Data::Result(one, other) | Data::Map { key: one, value: other, .. } => {
                [one.generic_objects(), other.generic_objects()].concat()
            }
            Data::Tuple(parts) => parts.iter().flat_map(Data::generic_objects).collect(),
            Data::Object { .. } | Data::Unit | Data::Scalar(_) | Data::Ordering | Data::String | Data::OsPath | Data::Named(_) => Vec::new(),
        }
    }

    /// Whether one that has one owner is in it, so that the whole value moves.
    pub fn moves(&self) -> bool {
        match self {
            Data::Object { moves, .. } => *moves,
            Data::List { of, .. } | Data::Boxed(of) | Data::Option(of) | Data::Bound(of) | Data::Array(of, _) | Data::Listed(of, _) | Data::Set { of, .. } => of.moves(),
            Data::Result(one, other) | Data::Map { key: one, value: other, .. } => one.moves() || other.moves(),
            Data::Tuple(parts) => parts.iter().any(Data::moves),
            Data::Unit | Data::Scalar(_) | Data::Ordering | Data::String | Data::OsPath | Data::Named(_) => false,
        }
    }

    /// Whether an object is in it outside of any list, box or map, so that a value has a fixed number of them: it can have a slot for each.
    pub fn has_loose_object(&self) -> bool {
        match self {
            Data::Object { .. } => true,
            Data::Option(of) | Data::Bound(of) | Data::Array(of, _) | Data::Listed(of, _) => of.has_loose_object(),
            Data::Result(ok, error) => ok.has_loose_object() || error.has_loose_object(),
            Data::Tuple(parts) => parts.iter().any(Data::has_loose_object),
            Data::List { .. }
            | Data::Boxed(_)
            | Data::Map { .. }
            | Data::Set { .. }
            | Data::Unit
            | Data::Scalar(_)
            | Data::Ordering
            | Data::String
            | Data::OsPath
            | Data::Named(_) => false,
        }
    }

    /// What stands for this type in the name of a type that has it as an argument.
    pub fn name(&self) -> String {
        match self {
            Data::Unit => "Unit".into(),
            Data::Scalar(name) => name.to_string(),
            Data::String => "String".into(),
            Data::OsPath => "OsPath".into(),
            Data::List { of, .. } => format!("Vec_{}", of.name()),
            Data::Boxed(of) => format!("Box_{}", of.name()),
            Data::Option(of) => format!("Option_{}", of.name()),
            Data::Ordering => "Ordering".into(),
            Data::Bound(of) => format!("Bound_{}", of.name()),
            Data::Result(ok, error) => format!("Result_{}_{}", ok.name(), error.name()),
            Data::Tuple(parts) => {
                format!("Tuple{}_{}", parts.len(), parts.iter().map(Data::name).collect::<Vec<_>>().join("_"))
            }
            Data::Array(of, len) | Data::Listed(of, len) => format!("Array{len}_{}", of.name()),
            Data::Map { key, value, .. } => format!("Map_{}_{}", key.name(), value.name()),
            Data::Set { of, .. } => format!("Set_{}", of.name()),
            Data::Named(name) | Data::Object { name, .. } => name.clone(),
        }
    }
}

/// A value that crosses as a stream, or the parameter that takes one.
#[derive(Clone)]
pub struct Nested {
    pub data: Data,
    /// The type of the value as Rust source.
    pub source: String,
    pub passed: Passed,
    /// Whether a type in it can hold itself, so that a value has no fixed depth.
    pub is_deep: bool,
}

/// How a function takes the value that the wrapper has made.
#[derive(Clone, Copy, PartialEq)]
pub enum Passed {
    ByValue,
    ByRef,
    AsSlice,
    /// As the `&Path` of a `PathBuf`, and the like.
    AsDeref,
    /// The same in an `Option`, and as the `Option<&[T]>` of an `Option<Vec<T>>`.
    AsOptionalDeref,
    /// As the `Option<&T>` of an `Option<T>`.
    AsOptionalRef,
    /// With borrows of its parts in place of these: see [`super::lent`].
    AsLent(Lent),
}

/// Where the value is that has the borrows.
#[derive(Clone, Copy, PartialEq)]
pub enum Lent {
    Itself,
    /// Behind a `&`, as `&Vec<&str>`.
    Behind,
    /// As a slice, `&[&str]`.
    List,
    /// As an `Option` of one.
    ListIfSome,
}

#[derive(Clone)]
pub struct Definition {
    pub name: String,
    /// The type as Rust source, with its arguments.
    pub source: String,
    pub is_enum: bool,
    /// One, except for an enum.
    pub variants: Vec<Variant>,
    /// Whether the crate may add variants. The wrappers belong to one version of it, so there are none to come, but
    /// rustc wants to hear about them.
    pub is_open: bool,
    /// Whether its fields cannot be borrowed, and are copied instead.
    pub is_packed: bool,
    /// Whether lists of it are copied as one block.
    pub is_flat: bool,
    /// Whether it can hold itself.
    pub is_recursive: bool,
    /// Whether it is, or is part of, a key of a map or an element of a set.
    pub is_key: bool,
}

#[derive(Clone)]
pub struct Variant {
    pub name: String,
    /// The name as Rust source; empty for a struct.
    pub ident: String,
    /// Each with its name, the name as Rust source and its type.
    pub fields: Vec<(String, String, Data)>,
}

/// A type that is no list or map of the standard library, and that the wrappers need an implementation for.
#[derive(Clone)]
pub enum Foreign {
    /// A map of another crate, with its key and value, all as Rust source.
    Map { source: String, key: String, value: String },
    /// `source` crosses as `by`. Without `is_made`, Rust cannot make one from that, and nothing takes one.
    StandIn { source: String, by: String, is_made: bool },
    /// An object, for each form of its type parameters: see [`crate::kinds::object::streamed`].
    Object { source: String, forms: Vec<Form>, words: u64, moves: bool },
    /// An `Rc` or an `Arc` of data. One with a name can be an object, so they have no implementation for all.
    Shared { source: String, held: Held },
    /// One that is [`crate::kinds::known`] by this name.
    Known { source: String, name: &'static str },
    /// A [`crate::kinds::os_text`] that owns its bytes.
    OsText { source: String, name: &'static str },
    /// What hashes the keys of a `HashMap` or a `HashSet`. Without `is_made`, Rust cannot make one, and nothing takes such a map.
    Hasher { source: String, is_made: bool },
}

/// What an `Rc` or an `Arc` holds.
#[derive(Clone, Copy)]
pub enum Held {
    Value,
    /// A `str`
    Text,
    /// A slice
    List,
}

impl Foreign {
    pub fn source(&self) -> &str {
        match self {
            Foreign::Map { source, .. }
            | Foreign::StandIn { source, .. }
            | Foreign::Object { source, .. }
            | Foreign::Shared { source, .. }
            | Foreign::Known { source, .. }
            | Foreign::OsText { source, .. }
            | Foreign::Hasher { source, .. } => source,
        }
    }
}

/// Why a type is no data.
#[derive(Clone)]
pub struct NotData<'tcx> {
    /// The part that is to blame, and what is wrong with it.
    pub ty: Ty<'tcx>,
    pub why: Cow<'static, str>,
    /// The fields on the way to it, the last one first.
    pub path: Vec<String>,
}

impl<'tcx> NotData<'tcx> {
    pub fn of(ty: Ty<'tcx>, why: impl Into<Cow<'static, str>>) -> Self {
        NotData { ty, why: why.into(), path: Vec::new() }
    }
}

/// What is known so far.
#[derive(Default)]
pub struct DataTypes<'tcx> {
    /// The structs and enums that are data, by the name in Blood.
    pub names: HashMap<Ty<'tcx>, String>,
    pub definitions: Vec<(Ty<'tcx>, Definition)>,
    pub refused: HashMap<Ty<'tcx>, NotData<'tcx>>,
    pub foreign: HashMap<Ty<'tcx>, Foreign>,
    /// Types without a mark that a type marked as `data` reaches, in the order in which they were found.
    pub reached: Vec<DefId>,
    /// Whether to add to `reached`.
    pub reaching: bool,
}

/// The part of the collector that this module uses.
pub type Cell<'tcx> = RefCell<DataTypes<'tcx>>;

/// Generic types that a type marked as `data` reaches.
pub type Generics = HashSet<DefId>;

/// What one question has added to [`DataTypes`]; if the answer is no, it goes away again.
#[derive(Default)]
pub struct Added<'tcx> {
    pub names: Vec<Ty<'tcx>>,
    pub foreign: Vec<Ty<'tcx>>,
}
