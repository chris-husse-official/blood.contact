//! What a type that is data is made of, and what is known of all of them.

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
    /// `flat` if the elements cross as one block, as Rust has them in memory.
    List {
        of: Box<Data>,
        flat: bool,
    },
    Boxed(Box<Data>),
    Option(Box<Data>),
    Result(Box<Data>, Box<Data>),
    Tuple(Vec<Data>),
    Array(Box<Data>, u64),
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

    /// What stands for this type in the name of a type that has it as an argument.
    pub fn name(&self) -> String {
        match self {
            Data::Unit => "Unit".into(),
            Data::Scalar(name) => name.to_string(),
            Data::String => "String".into(),
            Data::List { of, .. } => format!("Vec_{}", of.name()),
            Data::Boxed(of) => format!("Box_{}", of.name()),
            Data::Option(of) => format!("Option_{}", of.name()),
            Data::Result(ok, error) => format!("Result_{}_{}", ok.name(), error.name()),
            Data::Tuple(parts) => {
                format!("Tuple{}_{}", parts.len(), parts.iter().map(Data::name).collect::<Vec<_>>().join("_"))
            }
            Data::Array(of, len) => format!("Array{len}_{}", of.name()),
            Data::Map { key, value, .. } => format!("Map_{}_{}", key.name(), value.name()),
            Data::Set { of, .. } => format!("Set_{}", of.name()),
            Data::Named(name) => name.clone(),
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
    /// As the `&[&str]` that borrows each text of a list.
    AsTexts,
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
}

impl Foreign {
    pub fn source(&self) -> &str {
        match self {
            Foreign::Map { source, .. } | Foreign::StandIn { source, .. } => source,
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
