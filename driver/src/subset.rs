//! What the consumer crate exposes: describes each marked item, or refuses it.
//!
//! The description holds no compiler types, so it outlives the analysis run.

mod closures;
mod chosen;
mod data;
mod elements;
mod fills;
mod futures;
mod instances;
mod leads;
mod returned;
mod values;

pub use self::data::{Data, Definition, Foreign, Nested, Passed};

use self::data::NotData;
use crate::borrows::{self, Source};
use crate::closures::{self as calls, Closure};
use crate::encode::words;
use crate::erased::{self, Needs, Parameter};
use crate::exact;
use crate::generic;
use crate::marks::{self, ExposedFunction, ExposedType, Marked, Methods, Pointer, StandIn};
use crate::parcel;
use crate::traits::{self, Method, TraitMethod};
use rustc_ast::expand::allocator::AllocatorKind;
use rustc_hir::LangItem;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LOCAL_CRATE};
use rustc_middle::middle::stability::EvalResult;
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, TyCtxt, TypingEnv};
use rustc_span::{DUMMY_SP, Span, Symbol, kw, sym};
use rustc_target::spec::Os;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use instances::{Of, Offered};
use values::Serde;
pub use values::Value;

pub struct Crate {
    pub name: String,
    pub target: String,
    /// Each is a [`Shape::Plain`], a [`Shape::Object`], a [`Shape::Message`] or a [`Shape::Definition`].
    pub types: Vec<Shape>,
    pub functions: Vec<Function>,
    /// What moves values between Rust and a closure of Blood's: see [`crate::closures`].
    pub helpers: Vec<Function>,
    /// Whether a buffer of scalars is a block of `malloc`, which `free` can end. Rust's own allocator uses
    /// `malloc` on every Unix, and on wasm; elsewhere, or if a crate brings a `#[global_allocator]`, nobody knows.
    pub uses_malloc: bool,
    /// Rust's own allocator for this target is not `malloc`, so the wrappers bring one that is.
    pub needs_allocator: bool,
    /// Every struct and enum that a stream can hold.
    pub data: Vec<Definition>,
    /// The types of other crates that the streams need an implementation for.
    pub foreign: Vec<Foreign>,
    pub skipped: Vec<Skipped>,
    /// For functions that take or give any value of Blood's.
    pub serde: Serde,
    /// The numbers that the generic types are compiled for: see [`crate::exact`].
    pub exact: Vec<usize>,
    /// The path of the function that gets a thread ready for calls that are not `async`.
    pub enter: Option<String>,
}

impl Crate {
    /// Whether any value crosses as a stream.
    pub fn uses_streams(&self) -> bool {
        self.shapes().any(|shape| matches!(shape, Shape::Nested(_)))
    }

    /// Every shape that crosses in a call, in either direction.
    fn shapes(&self) -> impl Iterator<Item = &Shape> {
        let functions = self.functions.iter().chain(&self.helpers);
        functions.flat_map(|f| {
            let of_closures = f.parameters.iter().filter_map(|(_, shape)| match shape {
                Shape::Closure(closure) => Some(closure.parameters.iter().map(|p| &p.shape)),
                _ => None,
            });
            let own = f.parameters.iter().map(|(_, shape)| shape).chain([&f.result]).chain(&f.error);
            own.chain(of_closures.flatten())
        })
    }

    /// The type parameters that Blood gives, of every type and function.
    fn elements(&self) -> impl Iterator<Item = &Parameter> {
        let of_types = self.types.iter().filter_map(|shape| match shape {
            Shape::Object(object) => Some(&object.elements),
            _ => None,
        });
        of_types.chain(self.functions.iter().map(|f| &f.elements)).flatten()
    }

    pub fn is_generic(&self) -> bool {
        self.elements().next().is_some()
    }

    /// Whether Rust writes or reads values of Blood that it keeps.
    pub fn keeps_serde_values(&self) -> bool {
        self.elements().any(|e| e.uses_serde())
    }

    /// Says of each type and value of data whether it can hold itself.
    fn find_recursive(&mut self) {
        let (recursive, holders) = parcel::recursive(&self.data);
        self.data.iter_mut().for_each(|d| d.is_recursive = recursive.contains(&d.name));
        let look_at = |shape: &mut Shape| {
            if let Shape::Nested(nested) = shape {
                let mut names = HashSet::new();
                nested.data.names(&mut names);
                nested.is_deep = names.iter().any(|name| holders.contains(*name));
            }
        };
        for f in self.functions.iter_mut().chain(&mut self.helpers) {
            for (_, shape) in &mut f.parameters {
                match shape {
                    Shape::Closure(closure) => closure.shapes().for_each(look_at),
                    shape => look_at(shape),
                }
            }
            [&mut f.result].into_iter().chain(&mut f.error).for_each(look_at);
        }
    }

    /// The wrapper that says where the stack ends, if a type can hold itself. Blood's side asks it, too.
    pub fn stack_symbol(&self) -> Option<String> {
        let is_deep = |shape: &Shape| matches!(shape, Shape::Nested(Nested { is_deep: true, .. }));
        self.shapes().any(is_deep).then(|| format!("__blood_{}__0stack", self.name))
    }

    /// The wrapper that frees the buffers of a result. No function has such a name.
    pub fn release_symbol(&self) -> String {
        format!("__blood_{}__0release", self.name)
    }
}

/// A public method of an exposed type that Blood does not get, or a type whose public fields it does not get.
pub struct Skipped {
    /// `Type::method` or `Type`, by the type's name in Blood
    pub item: String,
    pub reason: String,
}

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
    /// read where they are: see [`crate::exact`].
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
            Shape::Plain(Plain { kind: PlainKind::Option, variants }) => variants[1].fields[0].shape.opaque(),
            Shape::Plain(Plain { kind: PlainKind::Tuple | PlainKind::Several, variants }) => {
                variants[0].fields.iter().find_map(|part| part.shape.opaque())
            }
            Shape::Plain(Plain { kind: PlainKind::Parts(_), variants }) => {
                variants.iter().flat_map(|v| &v.fields).find_map(|part| part.shape.opaque())
            }
            _ => None,
        }
    }

    /// What such an `Option` may hold, if that is an object or a borrow: `None` for plain data. As a parameter it
    /// crosses like the value alone, with a `bool` in front.
    pub fn optional(&self) -> Option<&Shape> {
        let Shape::Plain(Plain { kind: PlainKind::Option, variants }) = self else { return None };
        let some = &variants[1].fields[0].shape;
        matches!(some, Shape::Str | Shape::Slice { .. } | Shape::Ref { .. } | Shape::Object(_))
            .then_some(some)
    }

    /// Whether it is a `&mut` slice, or has one in it.
    pub fn has_places(&self) -> bool {
        match self {
            Shape::Slice { mutable, .. } => *mutable,
            Shape::Plain(plain) => plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.has_places()),
            _ => false,
        }
    }

    /// The object that such a result refers to as `&mut`. Blood calls its `&mut self` methods by where it is.
    fn lent_mut(&self) -> Option<&Object> {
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
    fn has_loose_parts(&self) -> bool {
        match self {
            Shape::Scalar(name) => is_loose(name),
            Shape::Plain(Plain { kind: PlainKind::Tuple | PlainKind::Array, .. }) => true,
            Shape::Plain(plain) => {
                plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.has_loose_parts())
            }
            _ => false,
        }
    }

    /// Whether a value of a type that Blood gives is it or a part of it.
    fn has_value(&self) -> bool {
        match self {
            Shape::Value { .. } => true,
            Shape::Plain(plain) => plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.has_value()),
            Shape::Ref { to, .. } | Shape::Copied(to) => to.has_value(),
            _ => false,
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
            Shape::Plain(plain) => {
                plain.variants.iter().flat_map(|v| &v.fields).flat_map(|f| f.shape.objects()).collect()
            }
            Shape::Closure(closure) => {
                let gets = closure.parameters.iter().map(|given| &given.shape);
                gets.chain(closure.answers().map(|answer| &answer.shape)).flat_map(Shape::objects).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Whether such a result is or holds a borrow.
    fn borrows(&self) -> bool {
        match self {
            Shape::Str | Shape::Slice { .. } | Shape::Ref { .. } | Shape::Copied(_) => true,
            Shape::Object(object) => object.lifetimes > 0,
            Shape::Plain(plain) => plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.borrows()),
            _ => false,
        }
    }

    /// Whether such a value may own a buffer that crosses as it is.
    pub fn owns_buffer(&self) -> bool {
        match self {
            Shape::String | Shape::Vec(_) | Shape::Cow(_) | Shape::Message { .. } => true,
            Shape::Plain(plain) => {
                plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.owns_buffer())
            }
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
            Shape::Plain(plain) => {
                plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.holds_element())
            }
            _ => false,
        }
    }
}

#[derive(Clone)]
pub struct Plain {
    pub kind: PlainKind,
    /// One, except for an enum or `Option`.
    pub variants: Vec<Variant>,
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

/// Which function of a type or of a module is described.
enum Called<'a> {
    /// One that the type has by itself or from a trait that its mark names.
    Method { name: Symbol, of: Of },
    ByTrait(&'a TraitMethod),
    Free(&'a ExposedFunction),
}

pub struct Function {
    pub owner: Option<String>,
    pub name: String,
    pub path: String,
    pub symbol: String,
    /// A second wrapper for a `&mut self` method, if Rust lends such objects as `&mut`: see [`Shape::lent_mut`].
    pub lent_symbol: Option<String>,
    /// The types that Blood fills in.
    pub generics: Vec<Value>,
    pub parameters: Vec<(String, Shape)>,
    /// The result, or `T` of a `Result<T, E>`.
    pub result: Shape,
    pub error: Option<Shape>,
    /// What each lifetime in the result comes from, in the order in which they stand in it. None: `'static`.
    pub borrows: Vec<Vec<Source>>,
    /// The type parameters that Blood gives.
    pub elements: Vec<Parameter>,
    /// Only for a function that returns a future. `result` and `error` are what the future gives.
    pub awaited: Option<Awaited>,
    /// What stands before and after the call, if its result goes into a box.
    pub around: (String, String),
    /// Whether it gives an `Option<Result<T, E>>` that crosses as a `Result<Option<T>, E>`.
    pub is_turned: bool,
    /// What the wrapper puts in front of `self` to get to what the exposed pointer leads to.
    pub through: &'static str,
    /// Where the arguments for an array begin, and how many it has.
    pub arrays: Vec<(usize, usize)>,
}

impl Function {
    /// Whether any argument crosses as a stream. Those of one call share one.
    pub fn takes_a_stream(&self) -> bool {
        self.parameters.iter().any(|(_, shape)| matches!(shape, Shape::Nested(_)))
    }

    /// Whether the result, or the error, crosses as one.
    pub fn gives_a_stream(&self) -> bool {
        [&self.result].into_iter().chain(&self.error).any(|shape| matches!(shape, Shape::Nested(_)))
    }

    /// What Rust hands to Blood: the result, and what it passes to closures.
    fn handed(&self) -> impl Iterator<Item = &Shape> {
        let closures = self.parameters.iter().filter_map(|(_, shape)| match shape {
            Shape::Closure(closure) => Some(&closure.parameters),
            _ => None,
        });
        closures.flatten().map(|given| &given.shape).chain([&self.result])
    }

    pub fn takes_a_closure(&self) -> bool {
        self.parameters.iter().any(|(_, shape)| matches!(shape, Shape::Closure(_)))
    }

    /// Whether any argument is of a type that can hold itself.
    pub fn takes_deep_data(&self) -> bool {
        self.parameters.iter().any(|(_, shape)| matches!(shape, Shape::Nested(Nested { is_deep: true, .. })))
    }
}

pub struct Awaited {
    /// The path of the function that runs the future to its end.
    pub block_on: String,
    pub start: Option<Start>,
}

/// The other way to call such a function: the future goes on by itself while Blood does something else.
pub struct Start {
    /// The path of the function that hands a future to the runtime.
    pub spawn: String,
    /// The type of the operation in Blood.
    pub type_name: String,
    /// The wrapper that starts it, and the one that waits for its result.
    pub symbol: String,
    pub wait: String,
    /// The parameters that the operation borrows until it has ended.
    pub lent: Vec<usize>,
    /// The ones that it may change until then, an object or a slice: Blood gives each away, and gets it back at the end.
    /// The operation has copies of all others.
    pub taken: Vec<usize>,
}

/// Describes the crate. Everything that cannot cross is reported as a compile error, or as skipped if the
/// mark allows that.
pub fn collect(tcx: TyCtxt<'_>) -> Crate {
    let mut marked = marks::collect(tcx);
    tcx.dcx().abort_if_errors();
    let mut paths = paths_from_root(tcx);
    let mut generic_data = data::Generics::new();
    for item in Collector::new(tcx, paths.clone(), &marked, data::Generics::new()).reached_types() {
        if tcx.generics_of(item).is_empty() {
            let holder = marked.types.iter().find(|t| t.is_data).expect("one that reaches it");
            let (name, span) = (tcx.item_name(item), holder.span);
            paths.entry(item).or_insert_with(|| data::path_of(tcx, item));
            marked.types.push(ExposedType {
                item,
                pointer: None,
                alias: None,
                name,
                span,
                methods: Methods::None,
                traits: Vec::new(),
                elements: Vec::new(),
                with: Vec::new(),
                is_exact: false,
                is_data: false,
            });
        } else {
            generic_data.insert(item);
        }
    }
    tcx.dcx().abort_if_errors();
    let mut collector = Collector::new(tcx, paths, &marked, generic_data);
    collector.check_runtime(&marked);
    collector.check_stand_ins();
    collector.check_with(&marked.types, &marked.functions);
    // In this order because each step relies on what the one before has checked.
    marked.types.iter().enumerate().for_each(|(i, _)| collector.check_type(i));
    tcx.dcx().abort_if_errors();
    marked.types.iter().for_each(|t| collector.set_elements(t));
    tcx.dcx().abort_if_errors();
    collector.find_takers();
    let mut types: Vec<_> = marked.types.iter().filter_map(|t| collector.exposed_type(t)).collect();
    tcx.dcx().abort_if_errors();
    let mut functions = Vec::new();
    for t in &marked.types {
        functions.extend(collector.methods(t));
    }
    for f in &marked.functions {
        let item = f.item;
        // Serde says itself what each type parameter is.
        let args = if collector.asks_serde(item) {
            collector.scope = Vec::new();
            Ok(ty::GenericArgs::identity_for_item(tcx, item))
        } else {
            let args = collector.function_arguments(item, &collector.choice_of(f));
            let args = args.map_err(|why| f.with.first().map_or(why, |with| collector.why_not_with(with)));
            collector.scope = args.as_ref().map_or(vec![], |args| erased::new_parameters(tcx, item, args, 0));
            args
        };
        match args.and_then(|args| collector.function((item, args), None, Called::Free(f))) {
            Ok(function) => functions.push(function),
            Err(why) => {
                let message = format!("cannot be exposed: {why}. Change the function, or remove its mark");
                collector.error(f.span, &tcx.def_path_str(item), &message);
            }
        }
    }
    let messages = functions.iter().filter_map(|f: &Function| match &f.error {
        Some(message @ Shape::Message { name, .. }) => Some((name, message.clone())),
        _ => None,
    });
    types.extend(messages.collect::<BTreeMap<_, _>>().into_values());
    let generic = collector.generic_definitions(&types);
    types.extend(generic.into_iter().map(Shape::Definition));
    // No function or type has a name that starts with a digit, so none can have the symbols that are made here.
    let lent: BTreeSet<_> = functions
        .iter()
        .flat_map(Function::handed)
        .filter_map(|s| Some(s.lent_mut()?.name.clone()))
        .collect();
    for f in &mut functions {
        if let Some((name, Shape::Ref { mutable: true, to })) = f.parameters.first()
            && let ("self", Shape::Object(object)) = (name.as_str(), &**to)
            && lent.contains(&object.name)
        {
            let item = f.symbol.strip_prefix(&collector.prefix).expect("every symbol starts with it");
            f.lent_symbol = Some(format!("{}__0lent{item}", collector.prefix));
        }
    }
    let is_unix = tcx.sess.target.families.iter().any(|f| f == "unix");
    let is_wasm = tcx.sess.target.is_like_wasm;
    let mut krate = Crate {
        name: tcx.crate_name(LOCAL_CRATE).to_string(),
        target: tcx.sess.opts.target_triple.tuple().to_string(),
        uses_malloc: (is_unix || is_wasm) && tcx.allocator_kind(()) != Some(AllocatorKind::Global),
        // WASI has a C library, and Rust uses its `malloc`.
        needs_allocator: is_wasm && tcx.sess.target.os == Os::Unknown,
        types,
        functions,
        helpers: Vec::new(),
        data: collector.definitions(),
        foreign: collector.foreign(),
        skipped: collector.skipped,
        serde: collector.serde,
        exact: collector.exact,
        enter: collector.runtime.enter,
    };
    futures::check_names(&mut krate);
    exact::settle(&mut krate, &marked.types);
    krate.helpers = calls::helpers(&collector.prefix, &mut krate.functions);
    krate.find_recursive();
    krate
}

/// A path for every type and function that code in a child module of the crate root can name.
fn paths_from_root(tcx: TyCtxt<'_>) -> HashMap<DefId, String> {
    let mut paths = HashMap::new();
    let mut modules = VecDeque::from([(CRATE_DEF_ID, "crate".to_string())]);
    while let Some((module, module_path)) = modules.pop_front() {
        for child in tcx.module_children_local(module) {
            let Res::Def(kind, item) = child.res else { continue };
            if !matches!(
                kind,
                DefKind::Struct
                    | DefKind::Enum
                    | DefKind::TyAlias
                    | DefKind::Trait
                    | DefKind::Fn
                    | DefKind::Mod
            ) || !child.vis.is_accessible_from(CRATE_DEF_ID, tcx)
                || child.ident.name == kw::Underscore
                || paths.contains_key(&item)
            {
                continue;
            }
            let path = format!("{module_path}::{}", child.ident);
            if let (DefKind::Mod, Some(module)) = (kind, item.as_local()) {
                modules.push_back((module, path.clone()));
            }
            paths.insert(item, path);
        }
    }
    paths
}

/// Whether the method or the `impl` it stands in is `#[doc(hidden)]`.
fn is_hidden(tcx: TyCtxt<'_>, method: DefId) -> bool {
    tcx.is_doc_hidden(method) || tcx.is_doc_hidden(tcx.parent(method))
}

/// Why a type cannot cross. Printed only when it is reported: rustc wants short type names in errors only.
struct Refusal<'tcx> {
    ty: Ty<'tcx>,
    why: Cow<'static, str>,
}

/// For a type parameter that is not one of the container.
const NOT_FILLED: &str = "generic: pick its types in the mark, `with = [..]`, or expose it through a free function";
const NOT_LISTED: &str = "not in the list of `blood::expose`";
const UNSUPPORTED: &str = "cannot cross to Blood";
const CHANGES_A_COPY: &str =
    "would change a copy: only objects, texts and lists of numbers can be changed in place";
const STAYS: &str = "owns a text or a list that stays in Rust: return its parts, or a copy of it";
const NAMELESS: &str = "has no name, and Blood needs one:";
/// How a generic type is exposed.
const EXAMPLE: &str = "`#[blood::expose] pub type Name = Type<u8>;`";
const GENERIC: &str =
    "is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub type`";

const CLOSURE_OF_VALUES: &str = "is a closure of Rust's that gets or gives a value of a type parameter, and Blood can only call \
                                 those for types of Rust: write a `pub type` for one type";

/// For a container `name` of any values where the values are `Copy`, or the other way round.
fn other_copies(name: Symbol) -> String {
    format!(
        "is `{name}` but for the bound `Copy`, and values with it are of another type in Rust: ask for it both in \
         `pub type {name}<T: Copy>` and here, or in neither"
    )
}

struct Collector<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    /// What every symbol of this crate starts with.
    prefix: String,
    paths: HashMap<DefId, String>,
    types: &'a [ExposedType],
    /// The exposed free functions.
    functions: &'a [ExposedFunction],
    runtime: futures::Runtime,
    /// The type parameters of the function that is being described.
    values: Vec<Value>,
    serde: Serde,
    /// Every symbol so far, with the item it is for and where to report that one.
    symbols: HashMap<String, (String, Span)>,
    /// The opaque types without their lifetimes, once [`Self::exposed_type`] has described them.
    objects: HashMap<Ty<'tcx>, Object>,
    /// The names of the errors that cross as text, each with its type, if it has one of that name, and the
    /// first function that returns it.
    messages: HashMap<String, (Option<DefId>, String)>,
    skipped: Vec<Skipped>,
    /// What the values in each generic type have, by its name.
    elements: HashMap<Symbol, Needs>,
    /// The parameters of generic types for which a value can get in: see `leads.rs`.
    takers: BTreeSet<(Symbol, usize)>,
    /// The type parameters of what is described at the moment.
    scope: Vec<Symbol>,
    stand_ins: &'a [StandIn],
    generic_data: data::Generics,
    data: data::Cell<'tcx>,
    exact: Vec<usize>,
}

impl<'a, 'tcx> Collector<'a, 'tcx> {
    fn new(
        tcx: TyCtxt<'tcx>,
        paths: HashMap<DefId, String>,
        marked: &'a Marked,
        generic_data: data::Generics,
    ) -> Self {
        Collector {
            tcx,
            prefix: format!("__blood_{}", tcx.crate_name(LOCAL_CRATE)),
            paths,
            types: &marked.types,
            functions: &marked.functions,
            runtime: Default::default(),
            values: Vec::new(),
            serde: None,
            symbols: HashMap::new(),
            objects: HashMap::new(),
            messages: HashMap::new(),
            skipped: Vec::new(),
            elements: HashMap::new(),
            takers: BTreeSet::new(),
            scope: Vec::new(),
            stand_ins: &marked.stand_ins,
            generic_data,
            data: Default::default(),
            exact: marked.exact.iter().copied().collect(),
        }
    }

    fn error(&self, span: Span, item: &str, message: &str) {
        self.tcx.dcx().span_err(span, format!("`{item}` {message}"));
    }

    fn exposed(&self, item: DefId) -> Option<&ExposedType> {
        self.types.iter().find(|t| t.item == item)
    }

    /// The type with what its parameters stand for, whatever its lifetimes are.
    fn exposed_as(&self, ty: Ty<'tcx>) -> Option<&ExposedType> {
        self.exposed_with(ty).map(|(t, _)| t)
    }

    /// The same, and which parameter stands for each of the type's own.
    fn exposed_with(&self, ty: Ty<'tcx>) -> Option<(&ExposedType, Vec<usize>)> {
        let ty = self.erased(ty);
        self.types.iter().find_map(|t| Some((t, erased::matched(self.tcx, t, ty)?)))
    }

    /// The opaque type as it is used in what is described at the moment.
    fn object(&self, ty: Ty<'tcx>) -> Option<Object> {
        if self.objects.is_empty() {
            return None;
        }
        let (t, of) = self.exposed_with(ty)?;
        let object = self.objects.get(&self.erased(t.ty(self.tcx)))?.clone();
        let path = object_path(&self.paths[&t.named()], object.lifetimes, &of);
        let of = of.iter().map(|p| self.scope[*p].to_string()).collect();
        Some(Object { path, of, ..object })
    }

    fn erased(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        self.tcx.erase_and_anonymize_regions(ty)
    }

    /// The symbol of the wrapper `name` for `item`, or why there can be none.
    fn symbol(&mut self, name: &str, item: String, span: Span) -> Result<String, String> {
        let symbol = format!("{}__{name}", self.prefix);
        if !symbol.is_ascii() {
            return Err(format!("its wrapper would be the symbol `{symbol}`, which is not ASCII"));
        }
        if let Some((other, _)) = self.symbols.get(&symbol) {
            return Err(format!("its wrapper would be `{symbol}`, and `{other}` has that one already"));
        }
        self.symbols.insert(symbol.clone(), (item, span));
        Ok(symbol)
    }

    // ---- types

    /// What has to hold before [`Self::plain`] and [`Self::shape`] may look at the `i`-th exposed type.
    fn check_type(&self, i: usize) {
        let (tcx, t) = (self.tcx, &self.types[i]);
        let error = |message: &str| self.error(t.span, t.name.as_str(), message);
        if t.alias.is_none() && tcx.generics_of(t.item).requires_monomorphization(tcx) {
            error(&format!("is generic: give it its parameters, as in {EXAMPLE}"));
        } else if t.alias.is_some() && self.crosses_as_it_is(t.ty(tcx)) {
            error("needs no mark: such a value crosses to Blood as it is");
        }
        if !self.paths.contains_key(&t.named()) {
            error("cannot be named from the crate root: make its module public or re-export it");
        }
        for of in &t.traits {
            let name = tcx.item_name(*of);
            if !self.paths.contains_key(of) {
                error(&format!(
                    "gets methods of `{name}`, which cannot be named from the crate root: re-export the trait"
                ));
            } else if !self.has_trait(t, *of) {
                error(&format!("does not implement `{name}`, at least not for every lifetime"));
            }
        }
        for other in &self.types[..i] {
            if self.erased(other.ty(tcx)) == self.erased(t.ty(tcx)) {
                error(&format!("is already exposed as `{}`: Blood needs one name for it", other.name));
            } else if other.name == t.name {
                let path = tcx.def_path_str(other.item);
                let how = self.another_name(t).or(self.another_name(other)).unwrap_or("rename one".into());
                error(&format!("has the same name in Blood as `{path}`: {how}"));
            }
        }
    }

    /// How a type of another crate gets another name in Blood. `None` for one that the crate itself has named.
    fn another_name(&self, t: &ExposedType) -> Option<String> {
        let is_named_here = t.alias.is_some() || t.item.is_local();
        let path = with_no_trimmed_paths!(self.tcx.def_path_str(t.item));
        (!is_named_here)
            .then(|| format!("give one a name of its own, as in `#[blood::expose] pub use {path} as Other;`"))
    }

    /// Whether this is a text, a list, an `Option`, or an order between two values.
    fn crosses_as_it_is(&self, ty: Ty<'tcx>) -> bool {
        let named = |plain: &Plain| matches!(plain.kind, PlainKind::Struct(_) | PlainKind::Enum(_));
        ty.ty_adt_def().is_some_and(|adt| self.is_option(adt))
            || self.plain(ty).is_some_and(|shape| !matches!(shape, Shape::Plain(plain) if named(&plain)))
    }

    fn exposed_type(&mut self, t: &ExposedType) -> Option<Shape> {
        let (tcx, env) = (self.tcx, TypingEnv::fully_monomorphized());
        let ty = t.ty(tcx);
        self.scope = t.elements.clone();
        if let Some(plain) = self.plain(ty) {
            if !t.elements.is_empty() {
                self.error(
                    t.span,
                    t.name.as_str(),
                    "is plain data with a type parameter. Give it a private field, which makes it an object, or \
                     give the parameter a type",
                );
                return None;
            }
            if matches!(&plain, Shape::Plain(Plain { kind: PlainKind::Ordering, .. })) {
                self.error(t.span, t.name.as_str(), "needs no mark: Blood has this type");
                return None;
            }
            return Some(plain);
        }
        let not_data = match self.data_type(ty) {
            Ok(Data::Named(_)) => return Some(Shape::Definition(self.definition(ty))),
            Ok(_) if t.is_data => {
                self.error(t.span, t.name.as_str(), "needs no mark: such a value crosses to Blood as it is");
                return None;
            }
            // A list or a map with a mark of its own is one that stays in Rust.
            Ok(_) => None,
            Err(why) if t.is_data => {
                self.report_not_data(t, &why);
                return None;
            }
            Err(why) => Some(why),
        };
        let refuse = |this: &Self, message: &str| {
            this.error(t.span, t.name.as_str(), message);
            None
        };
        let has = |trait_| generic::implements(tcx, generic::env_of(tcx, t), trait_, ty);
        // Blood knows no type that is copied and has a type parameter of Rust: such a value has one owner there, and `clone`.
        // A borrow is none of these values.
        let is_copy = (t.elements.is_empty() || t.pointer == Some(Pointer::Ref))
            && has(tcx.require_lang_item(LangItem::Copy, DUMMY_SP));
        let send = has(tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library"));
        let sync = has(tcx.require_lang_item(LangItem::Sync, DUMMY_SP));
        // Those of a type that is not generic are its parameters, too.
        let lifetimes = tcx.generics_of(t.named()).count() - t.elements.len();
        let ty = self.erased(ty);
        if !ty.is_sized(tcx, env) {
            return refuse(self, "has no fixed size, so Blood cannot store it");
        }
        let (mut size, mut align) = (0, 1);
        for of_values in erased::sizes(&vec![true; t.elements.len()], &self.exact) {
            let ty = self.erased(t.sized(tcx, |p| of_values[p]));
            match tcx.layout_of(env.as_query_input(ty)) {
                Ok(layout) => {
                    size = size.max(layout.size.bytes());
                    align = align.max(layout.align.abi.bytes());
                }
                Err(e) => return refuse(self, &format!("has no layout: {e}")),
            }
        }
        let mut drop_symbol = None;
        if !is_copy {
            match self.symbol(&format!("{}__drop", t.name), t.name.to_string(), t.span) {
                Ok(symbol) => drop_symbol = Some(symbol),
                Err(why) => return refuse(self, &format!("cannot be exposed: {why}. Rename it")),
            }
        }
        let own: Vec<usize> = (0..t.elements.len()).collect();
        let (name, path) = (t.name.to_string(), object_path(&self.paths[&t.named()], lifetimes, &own));
        let elements = erased::named(&t.elements, self.elements.get(&t.name).unwrap_or(&Needs::new()));
        let of = t.elements.iter().map(Symbol::to_string).collect();
        let object = Object { name, path, size, align, lifetimes, drop_symbol, send, sync, elements, of };
        self.objects.insert(ty, object.clone());
        // Whoever reads the type would think that Blood sees the fields, too.
        if let (Some(why), ty::Adt(adt, _)) = (not_data, ty.kind())
            && adt.all_fields().any(|field| adt.is_enum() || field.vis.is_public())
        {
            let reason = format!("is an object, and Blood does not see its fields: it {}", self.blame(&why));
            let mut note = tcx.dcx().struct_span_note(t.span, format!("`{}` {reason}", t.name));
            note.note("if Blood should see them, all have to be public data that Rust can copy");
            note.emit();
            self.skipped.push(Skipped { item: t.name.to_string(), reason });
        }
        Some(Shape::Object(object))
    }

    /// A type that crosses as words, together with the texts and lists that it owns.
    fn plain(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let mut unexposed = Vec::new();
        self.data(ty, &mut unexposed).filter(|_| unexposed.is_empty())
    }

    /// What [`Self::plain`] would be if the types in `unexposed` were exposed, too. This is the same on every
    /// target, so it may not ask for a layout. It descends only into what a value holds in place, and into
    /// the elements of a list only if they have a value of Blood in them, so it ends for recursive types.
    fn data(&self, ty: Ty<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
        if let Some(name) = scalar(ty) {
            return Some(Shape::Scalar(name));
        }
        if let Some(number) = erased::parameter(self.tcx, ty) {
            return Some(Shape::Element { number, name: self.scope.get(number)?.to_string() });
        }
        match *ty.kind() {
            ty::Char => Some(Shape::Scalar("char")),
            ty::Adt(adt, _) if self.is_duration(adt) => Some(Shape::Scalar("duration")),
            ty::Tuple(parts) if TUPLES.contains(&parts.len()) => {
                parts.iter().map(|part| self.data(part, unexposed)).collect::<Option<_>>().map(tuple)
            }
            ty::Array(of, len) => {
                let len = self.array_len(len).filter(|len| (1..=ARRAY_WORDS).contains(len))?;
                let of = self.data(of, unexposed)?;
                // A value of Blood has no stream to cross in.
                let most = if of.holds_element() { ARRAY_WORDS * 4 } else { ARRAY_WORDS };
                (words(&of) as u64 * len <= most)
                    .then(|| plain_parts(PlainKind::Array, vec![of; len as usize]))
            }
            ty::Tuple(fields) if fields.is_empty() => {
                let unit = Variant { name: String::new(), path: "()".into(), fields: Vec::new() };
                Some(Shape::Plain(Plain { kind: PlainKind::Unit, variants: vec![unit] }))
            }
            ty::Adt(adt, args) if self.is_option(adt) => Some(option(self.data(args.type_at(0), unexposed)?)),
            ty::Adt(adt, _) if self.is_string(adt) => Some(Shape::String),
            ty::Adt(adt, _) if self.tcx.is_lang_item(adt.did(), LangItem::OrderingEnum) => {
                let variant = |name: &str| Variant {
                    name: name.into(),
                    path: format!("rt::cmp::Ordering::{name}"),
                    fields: Vec::new(),
                };
                let variants = ["Less", "Equal", "Greater"].map(variant).to_vec();
                Some(Shape::Plain(Plain { kind: PlainKind::Ordering, variants }))
            }
            ty::Adt(adt, args) if bound_type(self.tcx) == Some(adt.did()) => {
                let of = self.data(args.type_at(0), unexposed)?;
                let variant = |name: &str, fields| Variant {
                    name: name.into(),
                    path: format!("rt::ops::Bound::{name}"),
                    fields,
                };
                let at = || vec![Field { name: "0".into(), ident: "0".into(), shape: of.clone() }];
                let variants = vec![
                    variant("Included", at()),
                    variant("Excluded", at()),
                    variant("Unbounded", Vec::new()),
                ];
                Some(Shape::Plain(Plain { kind: PlainKind::Bound, variants }))
            }
            ty::Adt(adt, args) if self.is_vec(adt) => {
                let is_global = self.has_global_allocator(args.type_at(1));
                // One that the crate exposes under a name is an object, and stays in Rust.
                let element = erased::parameter(self.tcx, args.type_at(0));
                if let Some(number) = element.filter(|_| is_global && self.exposed_with(ty).is_none()) {
                    return Some(Shape::Values { number, name: self.scope.get(number)?.to_string() });
                }
                if let Some(of) = scalar(args.type_at(0)).filter(|_| is_global) {
                    return Some(Shape::Vec(of));
                }
                if !is_global || self.exposed_with(ty).is_some() {
                    return None;
                }
                // A type of the crate may have a list of itself, and one with a type parameter is no data.
                let row = args.type_at(0);
                let parts = || row.walk().filter_map(|part| part.as_type());
                let is_known = |ty| self.exposed_with(ty).is_some_and(|(_, of)| !of.is_empty());
                if !parts().any(|ty| erased::parameter(self.tcx, ty).is_some()) || parts().any(is_known) {
                    return None;
                }
                Some(Shape::Rows(Box::new(self.data(row, unexposed)?)))
            }
            ty::Adt(adt, args) if self.tcx.is_diagnostic_item(sym::Cow, adt.did()) => {
                let owned = match *args.type_at(1).kind() {
                    ty::Str => Shape::String,
                    ty::Slice(of) => Shape::Vec(scalar(of)?),
                    _ => return None,
                };
                Some(Shape::Cow(Box::new(owned)))
            }
            ty::Adt(adt, args) => self.data_adt(ty, adt, args, unexposed),
            _ => None,
        }
    }

    /// How many an array has whose elements cross one by one: as arguments of their own, or as the parts of a tuple.
    fn several(&self, ty: Ty<'tcx>) -> Option<usize> {
        let ty::Array(_, len) = *ty.kind() else { return None };
        let len = self.array_len(len)? as usize;
        (len < 2 || TUPLES.contains(&len)).then_some(len)
    }

    /// The length of an array, which can be the value of a constant.
    fn array_len(&self, len: ty::Const<'tcx>) -> Option<u64> {
        let env = TypingEnv::fully_monomorphized();
        self.tcx.try_normalize_erasing_regions(env, len).unwrap_or(len).try_to_target_usize(self.tcx)
    }

    fn data_adt(
        &self,
        ty: Ty<'tcx>,
        adt: AdtDef<'tcx>,
        args: GenericArgsRef<'tcx>,
        unexposed: &mut Vec<DefId>,
    ) -> Option<Shape> {
        let tcx = self.tcx;
        // What has a lifetime holds a borrow somewhere, and that is no data.
        let has_lifetime = !borrows::lifetimes(tcx, ty).is_empty();
        if has_lifetime || adt.has_dtor(tcx) || adt.is_variant_list_non_exhaustive() {
            return None;
        }
        let (name, path) = match self.exposed_as(ty) {
            Some(exposed) => (exposed.name.to_string(), self.paths[&exposed.named()].clone()),
            None if adt.is_union() || !args.is_empty() || !self.is_nameable(adt) => return None,
            None => {
                unexposed.push(adt.did());
                Default::default()
            }
        };
        let mut variants = Vec::new();
        for variant in adt.variants() {
            if variant.is_field_list_non_exhaustive() {
                return None;
            }
            let mut fields = Vec::new();
            for field in &variant.fields {
                if !adt.is_enum() && !field.vis.is_public() {
                    return None;
                }
                let shape = self.data(field.ty(tcx, args), unexposed)?;
                fields.push(Field {
                    name: field.name.to_string(),
                    ident: field.ident(tcx).to_string(),
                    shape,
                });
            }
            let path = if adt.is_enum() { format!("{path}::{}", variant.ident(tcx)) } else { path.clone() };
            variants.push(Variant { name: variant.name.to_string(), path, fields });
        }
        let kind = if adt.is_enum() { PlainKind::Enum(name) } else { PlainKind::Struct(name) };
        Some(Shape::Plain(Plain { kind, variants }))
    }

    /// Any type a signature may mention somewhere. [`Self::parameter`], [`Self::result`] and
    /// [`Self::error_type`] decide what may stand where.
    fn shape(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        if let Some(plain) = self.plain(ty) {
            return Ok(plain);
        }
        if let Some(object) = self.object(ty) {
            return Ok(Shape::Object(object));
        }
        if let Some(value) = self.value_shape(ty) {
            return Ok(value);
        }
        let refuse = |why: &'static str| Err(Refusal { ty, why: why.into() });
        let not_data = match self.data_type(ty) {
            Ok(data) => return Ok(self.nested(ty, data, Passed::ByValue)),
            Err(why) => why,
        };
        match *ty.kind() {
            ty::Ref(_, to, mutability) => {
                let mutable = mutability.is_mut();
                if let ty::Slice(element) = *to.kind()
                    && let Some(list) = self.value_list(element)
                {
                    return Ok(Shape::Ref { mutable, to: Box::new(list) });
                }
                match *to.kind() {
                    ty::Str if !mutable => Ok(Shape::Str),
                    ty::Str => refuse(UNSUPPORTED),
                    ty::Slice(element) => match self.element(element) {
                        Ok(element) => Ok(Shape::Slice { mutable, element: Box::new(element) }),
                        Err(why) if mutable || self.could_have_c_layout(element) => Err(why),
                        Err(why) => {
                            let of = Box::new(self.data_type(element).map_err(|_| why)?);
                            Ok(Shape::Nested(Nested {
                                data: Data::List { of, flat: false },
                                source: format!("rt::vec::Vec<{}>", self.source(element)),
                                passed: Passed::AsSlice,
                                is_deep: false,
                            }))
                        }
                    },
                    _ => match self.shape(to)? {
                        to @ (Shape::Scalar(_)
                        | Shape::Plain(_)
                        | Shape::Object(_)
                        | Shape::Str
                        | Shape::Value { .. }
                        | Shape::Slice { mutable: false, .. }
                        | Shape::String
                        | Shape::Vec(_)
                        | Shape::Cow(_)
                        | Shape::Element { .. }
                        | Shape::Values { .. }
                        | Shape::Rows(_)) => Ok(Shape::Ref { mutable, to: Box::new(to) }),
                        Shape::Nested(_) if mutable => refuse(CHANGES_A_COPY),
                        Shape::Nested(nested) if nested.passed == Passed::ByValue => {
                            Ok(Shape::Nested(Nested { passed: Passed::ByRef, ..nested }))
                        }
                        _ => refuse(UNSUPPORTED),
                    },
                }
            }
            ty::Adt(adt, args) if self.is_option(adt) => Ok(option(self.shape(args.type_at(0))?)),
            ty::Tuple(parts) if TUPLES.contains(&parts.len()) => {
                let shape = |part| {
                    self.shape(part).map_err(|Refusal { ty: part, why }| Refusal {
                        ty,
                        why: format!("{UNSUPPORTED}: it holds a `{part}`, which {why}").into(),
                    })
                };
                Ok(tuple(parts.iter().map(shape).collect::<Result<_, _>>()?))
            }
            ty::Array(of, _) if self.several(ty).is_some() => {
                let len = self.several(ty).expect("it is");
                let shape = self.shape(of).map_err(|Refusal { ty: part, why }| Refusal {
                    ty,
                    why: format!("{UNSUPPORTED}: it holds a `{part}`, which {why}").into(),
                })?;
                Ok(plain_parts(PlainKind::Several, vec![shape; len]))
            }
            ty::Adt(adt, args)
                if args.types().next().is_some() && self.is_nameable(adt) && !self.is_result(adt) =>
            {
                let erased = self.erased(ty);
                if let Some(t) = self.types.iter().find(|t| erased::differs_in_copy(self.tcx, t, erased)) {
                    return Err(Refusal { ty, why: other_copies(t.name).into() });
                }
                let NotData { ty: part, why, .. } = not_data;
                let holds = if part != ty {
                    format!("holds a `{part}`, which ")
                } else if [data::NO_HASHER, data::PACKED].contains(&why) {
                    String::new()
                } else if args.types().next().is_some_and(|of| self.is_closure_of_values(of)) {
                    return refuse(CLOSURE_OF_VALUES);
                } else {
                    return refuse(GENERIC);
                };
                let why = format!(
                    "is no data: it {holds}{why}. As an object it needs a name: `#[blood::expose] \
                     pub type`"
                );
                Err(Refusal { ty, why: why.into() })
            }
            ty::Adt(adt, _) if adt.did().is_local() => refuse(self.how_to_expose(adt.did())),
            // Only these can be exposed at all.
            ty::Adt(adt, args) if args.len() == args.regions().count() && !adt.is_union() => {
                if self.is_nameable(adt) {
                    refuse(self.how_to_expose(adt.did()))
                } else {
                    refuse("is private to its crate, so it cannot be exposed to Blood")
                }
            }
            ty::Alias(ty::Opaque, _) => {
                refuse("has no name, and Blood needs one: return it alone, or in an `Option` or a `Result`")
            }
            // rustc wants the name of a type only for a message that it gets to see.
            _ => match not_data {
                NotData { ty: part, why, .. } if part == ty => refuse(why),
                NotData { ty: part, why, .. } => {
                    let why = format!("{UNSUPPORTED}: it holds a `{part}`, which {why}");
                    Err(Refusal { ty, why: why.into() })
                }
            },
        }
    }

    /// Whether it is up to the crate that a slice of this plain type can be read in place.
    fn could_have_c_layout(&self, ty: Ty<'tcx>) -> bool {
        self.plain(ty).is_some_and(|shape| !shape.owns_buffer() && !shape.has_loose_parts())
    }

    /// Whether it is a `dyn Fn` that has a type parameter in its signature.
    fn is_closure_of_values(&self, ty: Ty<'tcx>) -> bool {
        let ty::Dynamic(bounds, _) = ty.kind() else { return false };
        bounds.principal().is_some_and(|bound| self.tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some())
            && ty
                .walk()
                .any(|part| part.as_type().is_some_and(|ty| erased::parameter(self.tcx, ty).is_some()))
    }

    /// Whether a consumer crate has a path to the type, or can get one.
    fn is_nameable(&self, adt: AdtDef<'tcx>) -> bool {
        adt.did().is_local() || self.tcx.visible_parent_map(()).contains_key(&adt.did())
    }

    fn how_to_expose(&self, item: DefId) -> &'static str {
        if item.is_local() {
            "is not visible to Blood: mark it `#[blood::visible]`"
        } else {
            "is not exposed to Blood: re-export it with `#[blood::expose] pub use`"
        }
    }

    fn is_string(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_lang_item(adt.did(), LangItem::String)
    }

    /// Whether it is the `Duration` of the standard library, and the crate says nothing else about that.
    fn is_duration(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(Symbol::intern("Duration"), adt.did())
            && self.exposed(adt.did()).is_none()
            && self.stand_in(self.tcx.type_of(adt.did()).instantiate_identity()).is_none()
    }

    fn is_vec(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Vec, adt.did())
    }

    fn is_option(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Option, adt.did())
    }

    fn is_result(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Result, adt.did())
    }

    /// The element of a slice, which both languages read in place.
    fn element(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let plain = self.plain(ty).filter(|shape| !shape.owns_buffer());
        let why = match plain {
            // A list of these is another one in Rust: the wrapper moves the values.
            Some(shape @ Shape::Element { .. }) => return Ok(shape),
            Some(shape) if self.c_layout(ty).is_some_and(|(size, _)| size > 0) => return Ok(shape),
            Some(Shape::Plain(Plain { kind: PlainKind::Struct(_), .. })) => {
                "is not laid out as in C, so Blood cannot read a slice of it: add `#[repr(C)]` and use only \
                 fixed-size scalars and such structs as fields"
            }
            _ => "cannot be the element of a slice",
        };
        Err(Refusal { ty, why: why.into() })
    }

    /// Size and alignment, if the type has the layout that C gives its fields in declaration order.
    fn c_layout(&self, ty: Ty<'tcx>) -> Option<(u64, u64)> {
        let layout = self.tcx.layout_of(TypingEnv::fully_monomorphized().as_query_input(ty)).ok()?;
        let (size, align) = (layout.size.bytes(), layout.align.abi.bytes());
        match *ty.kind() {
            // In Blood these have 64 bits on every target.
            ty::Int(ty::IntTy::Isize) | ty::Uint(ty::UintTy::Usize) => (size == 8).then_some((size, align)),
            ty::Bool | ty::Int(_) | ty::Uint(_) | ty::Float(_) => Some((size, align)),
            ty::Adt(adt, _) if self.is_duration(adt) => None,
            ty::Adt(adt, args) if adt.is_struct() => {
                let (mut end, mut max_align) = (0u64, 1);
                for (i, field) in adt.non_enum_variant().fields.iter().enumerate() {
                    let (size, align) = self.c_layout(field.ty(self.tcx, args))?;
                    let offset = end.next_multiple_of(align);
                    if layout.fields.offset(i).bytes() != offset {
                        return None;
                    }
                    end = offset + size;
                    max_align = align.max(max_align);
                }
                (end.next_multiple_of(max_align) == size && max_align == align).then_some((size, align))
            }
            _ => None,
        }
    }

    // ---- functions

    fn methods(&mut self, t: &ExposedType) -> Vec<Function> {
        if let Methods::None = t.methods {
            return Vec::new();
        }
        if let Some(functions) = self.methods_of_closure(t) {
            return functions;
        }
        let tcx = self.tcx;
        let mut methods = self.own_methods(t);
        for mut some in self.methods_of_traits(t) {
            let of = tcx.parent(some.method.def_id);
            let is_taken = |name| methods.iter().any(|m: &Offered<'_>| m.name == name && tcx.parent(m.method.def_id) != of);
            if is_taken(some.name) {
                some.name = Symbol::intern(&format!("{}_", some.name));
            }
            if is_taken(some.name) {
                let reason = format!(
                    "`{}` has it, and the type has a method of its own, or of an earlier trait, with that name",
                    tcx.item_name(of)
                );
                self.skipped.push(Skipped { item: format!("{}::{}", t.name, some.name), reason });
            } else {
                methods.push(some);
            }
        }
        self.scope = t.elements.clone();
        let is_plain = !self.objects.contains_key(&self.erased(t.ty(tcx)));
        let of_traits: Vec<_> = (traits::METHODS.iter())
            .filter(|m| m.for_plain || !is_plain)
            .filter_map(|m| Some((m, m.find(tcx, t)?)))
            // A `Copy` type is copied in Blood itself.
            .filter(|(m, _)| {
                m.name != "duplicate" || self.objects[&self.erased(t.ty(tcx))].drop_symbol.is_some()
            })
            .collect();
        if let Methods::Listed(names) = &t.methods {
            let has = |name: Symbol| {
                methods.iter().any(|m| m.name == name)
                    || of_traits.iter().any(|(m, _)| m.name == name.as_str())
            };
            for name in names.iter().filter(|n| !has(n.name)) {
                let message = format!(
                    "has no public method `{name}`, neither of its own nor from a trait that Blood knows. For a \
                     method of another trait, name that: `traits = [Trait]`"
                );
                self.error(name.span, t.name.as_str(), &message);
            }
        }

        let no_self = self.why_no_self(t);
        let (mut functions, mut left_out) = (Vec::new(), Vec::new());
        for (of_trait, implemented) in of_traits {
            let item = format!("{}::{}", t.name, of_trait.name);
            let listed = match &t.methods {
                Methods::Listed(names) => match names.iter().find(|n| n.name.as_str() == of_trait.name) {
                    Some(name) => Some(name.span),
                    None => {
                        self.skipped.push(Skipped { item, reason: NOT_LISTED.into() });
                        continue;
                    }
                },
                _ => None,
            };
            if methods.iter().any(|m| m.name.as_str() == of_trait.name) {
                // Then this is the one that the list means, too.
                let reason = "the type has a method of its own with the name of this one from a trait".into();
                self.skipped.push(Skipped { item, reason });
                continue;
            }
            let function = implemented.and_then(|implemented| {
                let has_self = tcx.associated_item(implemented.0).is_method();
                match no_self.as_ref().filter(|_| has_self) {
                    Some(why) => Err(why.clone()),
                    None => self.function(implemented, Some(t), Called::ByTrait(of_trait)),
                }
            });
            match (function, listed) {
                (Ok(function), _) => functions.push(function),
                (Err(why), Some(span)) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. Take it out of `methods`"));
                }
                (Err(reason), None) => self.skipped.push(Skipped { item, reason }),
            }
        }
        let names: Vec<Symbol> = methods.iter().map(|some| some.name).collect();
        for (i, Offered { method, args, name, of }) in methods.into_iter().enumerate() {
            // The same for a value and for a borrow of it, say: the first one that can cross.
            if i > 0 && names[i - 1] == name && functions.last().is_some_and(|f: &Function| f.name == name.as_str()) {
                continue;
            }
            let is_last = names.get(i + 1) != Some(&name);
            let no_self = no_self.as_ref().filter(|_| method.is_method());
            let item = format!("{}::{name}", t.name);
            // Where to report a method that has to cross, and what to do about it.
            let with = t.with.iter().find(|with| {
                method.name() == with.method.name && (name == with.method.name || name == with.name())
            });
            let args = args.map_err(|why| with.map_or(why, |with| self.why_not_with(with)));
            let required = match &t.methods {
                _ if with.is_some() => with.map(|with| (with.method.span, "Take it out of `with`")),
                Methods::All if marks::is_marked(tcx, method.def_id, "skip") => {
                    self.skipped.push(Skipped { item, reason: "marked `blood::skip`".into() });
                    continue;
                }
                Methods::All => {
                    let fix = "Change the method, or skip it with `#[blood::skip]`";
                    Some((tcx.def_span(method.def_id), fix))
                }
                Methods::Possible if is_hidden(tcx, method.def_id) => {
                    let reason = "the crate hides it from its documentation".into();
                    left_out.push(Skipped { item, reason });
                    continue;
                }
                Methods::Possible | Methods::None => None,
                Methods::Listed(names) => match names.iter().find(|n| n.name == name) {
                    Some(name) => {
                        let fix =
                            "Take it out of `methods`, and write a free function around it if Blood needs it";
                        Some((name.span, fix))
                    }
                    None => {
                        self.skipped.push(Skipped { item, reason: NOT_LISTED.into() });
                        continue;
                    }
                },
            };
            let function = match no_self {
                Some(why) => Err(why.clone()),
                None => {
                    let is_serde = self.asks_serde(method.def_id);
                    let function = args.and_then(|args| {
                        // Its own type parameters come after those of the type.
                        if !is_serde {
                            let own = erased::new_parameters(tcx, method.def_id, args, t.elements.len());
                            self.scope.extend(own);
                        }
                        self.function((method.def_id, args), Some(t), Called::Method { name, of })
                    });
                    self.scope = t.elements.clone();
                    function
                }
            };
            match (function, required) {
                (Ok(function), _) => functions.push(function),
                (Err(_), _) if !is_last => {}
                (Err(why), Some((span, fix))) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. {fix}"));
                }
                (Err(reason), None) => left_out.push(Skipped { item, reason }),
            }
        }
        if !left_out.is_empty() {
            let message = format!("Blood does not get these methods of `{}`", t.name);
            let mut note = tcx.dcx().struct_span_note(t.span, message);
            left_out.iter().for_each(|s| {
                note.note(format!("`{}`: {}", s.item, s.reason));
            });
            note.emit();
        }
        self.skipped.extend(left_out);
        functions
    }

    /// Why a method of the type that takes `self` has to be asked for by name.
    fn why_no_self(&self, t: &ExposedType) -> Option<String> {
        let ty = t.ty(self.tcx);
        let is_possible = matches!(t.methods, Methods::Possible);
        if !is_possible || self.is_fixed_size(ty) || self.objects.contains_key(&self.erased(ty)) {
            return None;
        }
        Some(format!(
            "`{}` is data that Blood holds itself, so each call sends all of it to Rust: list the method in `methods` \
             if that is wanted",
            t.name
        ))
    }

    /// Describes a method of `owner` or a free function, or says why it cannot cross. For a method that `owner` has
    /// from a trait, `item` is the one in the `impl`.
    fn function(
        &mut self,
        method: Method<'tcx>,
        owner: Option<&ExposedType>,
        called: Called<'_>,
    ) -> Result<Function, String> {
        self.described(method, owner, called).map_err(|why| erased::readable(why, &self.scope))
    }

    fn described(
        &mut self,
        (item, args): Method<'tcx>,
        owner: Option<&ExposedType>,
        called: Called<'_>,
    ) -> Result<Function, String> {
        let tcx = self.tcx;
        let (of_trait, free, self_is) = match called {
            Called::ByTrait(of) => (Some(of), None, Of { by: "", is_behind: false }),
            Called::Free(free) => (None, Some(free), Of { by: "", is_behind: false }),
            Called::Method { of, .. } => (None, None, of),
        };
        let ident = tcx.opt_item_ident(item).expect("a function has a name");
        let bare_name = match called {
            Called::ByTrait(m) => Symbol::intern(m.name),
            Called::Free(free) => free.name,
            Called::Method { name, .. } => name,
        };
        if let EvalResult::Deny { feature, is_soft: false, .. } =
            tcx.eval_stability(item, None, DUMMY_SP, None)
        {
            return Err(format!("unstable: it needs the feature `{feature}`"));
        }
        let generics = tcx.generics_of(item);
        let of_alias = owner.is_some_and(|owner| owner.alias.is_some());
        let is_generic = generics.requires_monomorphization(tcx);
        // For all other functions with type parameters, `args` has a type for each that stands for no closure.
        let closures = self.closure_bounds(item, args)?;
        self.values = if of_trait.is_none() && self.asks_serde(item) {
            self.values(item, &closures)?
        } else {
            Vec::new()
        };
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args));
        if signature.safety.is_unsafe() || tcx.codegen_fn_attrs(item).safe_target_features {
            return Err("unsafe to call: expose a safe free function around it".into());
        }

        let of_named = tcx.trait_of_assoc(item);
        let is_filled = of_alias || is_generic || of_named.is_some();
        let signature = match of_trait {
            Some(m) => generic::normalized(tcx, item, m.signature(tcx, signature)),
            None if is_filled => generic::normalized(tcx, item, signature),
            None => signature,
        };
        let is_method = tcx.opt_associated_item(item).is_some_and(|item| item.is_method());
        let (signature, through) = match owner.filter(|owner| owner.pointer.is_some() && is_method) {
            Some(owner) => self.through_pointer(owner, item, signature)?,
            None => (signature, ""),
        };
        let boxed = self.boxed(item, signature.output(), &closures)?;
        let signature = match &boxed {
            Some(boxed) => {
                let types: Vec<_> = signature.inputs().iter().copied().chain([boxed.output]).collect();
                ty::FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
            }
            None => signature,
        };
        let names = tcx.fn_arg_idents(item).iter().enumerate();
        let names = names.map(|(i, ident)| ident.map_or(format!("arg{i}"), |ident| ident.name.to_string()));
        let mut names: Vec<String> = names.collect();
        if of_trait.is_some_and(|of| of.name == traits::VARIANT) {
            names[0] = "self".into();
        }
        let (signature, names, arrays) = self.one_by_one(signature, names);
        let elements = self.elements_of((item, args), of_trait.is_some(), signature, &closures)?;
        let mut parameters = Vec::new();
        for (ty, name) in signature.inputs().iter().zip(names) {
            let refused = |Refusal { ty, why }| format!("`{name}` has the type `{ty}`, which {why}");
            let shape = match self.closure(&closures, item, *ty) {
                Some(Err(why)) if why.ty != *ty => {
                    let Refusal { ty, why } = why;
                    return Err(format!("the closure `{name}` has `{ty}` in its type, which {why}"));
                }
                Some(closure) => Shape::Closure(Box::new(closure.map_err(refused)?)),
                None => self.parameter(*ty).map_err(|e| refused(self.about_value(e)))?,
            };
            parameters.push((name, shape));
        }
        self.check_made(&parameters, &elements)?;
        let future_gives = self.future_output(item, signature.output());
        let output = future_gives.unwrap_or(signature.output());
        let turned = self.turned(output);
        let (ok, error) = match *output.kind() {
            _ if turned.is_some() => turned.map(|(some, error)| (some, Some(error))).expect("it is"),
            ty::Adt(adt, args) if self.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
            _ => (output, None),
        };
        let takes_apart = of_trait.is_some_and(|of| of.name == traits::VARIANT);
        let result = if takes_apart { self.parts(ok, owner.expect("a method")) } else { self.result(ok) };
        let result = result.map_err(|e| if ok.is_ref() { e } else { self.about_value(e) });
        let result = result.map_err(|Refusal { ty, why }| format!("the result `{ty}` {why}"))?;
        // The error may be written as `<T as FromStr>::Err`.
        let error = error.map(|e| generic::normalized(tcx, item, e));
        let message_type = error.and_then(|e| self.named_error(e));
        let error = error.map(|e| self.error_type(item, e)).transpose()?;
        let alias = |ty| {
            let exposed = self.exposed_as(ty)?;
            let count = |alias| tcx.generics_of(alias).count() - exposed.elements.len();
            exposed.alias.map(|alias| (exposed.ty(tcx), count(alias)))
        };
        let bounds = tcx.predicates_of(item);
        // Those of the `impl` hold for every lifetime then: `generic::arguments` has seen to that, and `check_type` to
        // those of a trait that the mark names.
        let bounds = if takes_apart {
            Vec::new()
        } else if of_alias || of_named.is_some() {
            bounds.instantiate_own(tcx, args).map(|(bound, _)| bound).collect()
        } else {
            bounds.instantiate(tcx, args).predicates
        };
        let is_for_call = |bound: &ty::Clause<'tcx>| {
            let mut all = Vec::new();
            tcx.for_each_free_region(bound, |r| all.push(fills::is_for_call(r)));
            !all.is_empty() && all.into_iter().all(|is| is)
        };
        let bounds = closures.without(bounds).into_iter();
        let bounds = bounds.filter(|bound| !self.is_of_value(*bound) && !is_for_call(bound)).collect();
        borrows::check_bounds(tcx, bounds)?;
        let signature = self.without_closures(signature, output, &parameters)?;
        let known = borrows::Known::in_body(tcx, item, args, signature, output);
        let borrows = borrows::sources(&known, signature, ok, &result, &parameters, &alias)?;

        // `Self`, and the lifetimes, have no place there.
        let is_named = |p: &&ty::GenericParamDef| p.index > 0 && !matches!(p.kind, ty::GenericParamDefKind::Lifetime);
        let behind = |path: &str| match self_is.is_behind {
            true => format!("<{path} as rt::ops::Deref>::Target"),
            false => path.to_string(),
        };
        let (path, name, blood_name) = match owner {
            Some(owner) => (
                match (of_trait, of_named) {
                    (Some(m), _) => {
                        let object = self.objects.get(&self.erased(owner.ty(tcx))).map(|object| &object.path);
                        m.call(object.unwrap_or(&self.paths[&owner.named()]))
                    }
                    (None, Some(of)) => {
                        let object = self.objects.get(&self.erased(owner.ty(tcx))).map(|object| &object.path);
                        let path = object.unwrap_or(&self.paths[&owner.named()]);
                        // The arguments say which `impl` it is, or else the type of the result does.
                        let inputs = tcx.fn_sig(item).instantiate_identity().skip_binder().inputs();
                        let of_arguments = |p: &ty::GenericParamDef| {
                            let mut parts = inputs.iter().flat_map(|ty| ty.walk()).filter_map(|part| part.as_type());
                            parts.any(|ty| ty.is_param(p.index))
                        };
                        let named = tcx.generics_of(of).own_params.iter().filter(is_named);
                        let named = named.map(|p| match args[p.index as usize].as_type().filter(|_| !of_arguments(p)) {
                            Some(ty) => spelled(tcx, ty).unwrap_or("_".into()),
                            None => "_".into(),
                        });
                        let more = named.collect::<Vec<_>>().join(", ");
                        let more = if more.is_empty() { more } else { format!("<{more}>") };
                        format!("<{}{} as {}{more}>::{ident}", self_is.by, behind(path), self.paths[&of])
                    }
                    _ if !owner.elements.is_empty() || self_is.is_behind => {
                        format!("<{}>::{ident}", behind(&self.objects[&self.erased(owner.ty(tcx))].path))
                    }
                    _ => format!("{}::{ident}", self.paths[&owner.named()]),
                },
                format!("{}__{bare_name}", owner.name),
                format!("{}::{bare_name}", owner.name),
            ),
            None => {
                let path = self.paths.get(&item).ok_or(
                    "it cannot be named from the crate root: make its module public or re-export it",
                )?;
                (path.clone(), bare_name.to_string(), bare_name.to_string())
            }
        };
        let path = if of_trait.is_none() { path + &erased::named_in_call(tcx, item, args, |ty| self.path_of(ty)) } else { path };
        let block_on = future_gives.map(|_| self.block_on()).transpose()?;
        // Last, because these reserve the names.
        let named_at = owner.map(|owner| owner.span).or(free.map(|free| free.span));
        let span = named_at.filter(|_| !item.is_local()).unwrap_or(tcx.def_span(item));
        let symbol = self.symbol(&name, blood_name.clone(), span)?;
        let mut function = Function {
            owner: owner.map(|o| o.name.to_string()),
            name: bare_name.to_string(),
            path,
            symbol,
            lent_symbol: None,
            generics: std::mem::take(&mut self.values),
            parameters,
            result,
            error,
            borrows,
            elements,
            awaited: None,
            around: boxed.map(|boxed| boxed.around).unwrap_or_default(),
            is_turned: turned.is_some(),
            through,
            arrays,
        };
        if let Some(block_on) = block_on {
            let start = match self.start(item, owner, signature, output, &function) {
                Ok(start) => Some(start),
                Err(reason) => {
                    self.skipped.push(Skipped { item: futures::start_name(&function), reason });
                    None
                }
            };
            function.awaited = Some(Awaited { block_on, start });
        }
        if let Some(Shape::Message { name, .. }) = &function.error {
            self.messages.entry(name.clone()).or_insert((message_type, blood_name));
        }
        Ok(function)
    }

    /// The signature with an argument for each element of an array that cannot cross as a whole, and where those are.
    fn one_by_one(
        &self,
        signature: ty::FnSig<'tcx>,
        names: Vec<String>,
    ) -> (ty::FnSig<'tcx>, Vec<String>, Vec<(usize, usize)>) {
        let (mut types, mut all, mut arrays) = (Vec::new(), Vec::new(), Vec::new());
        for (ty, name) in signature.inputs().iter().zip(names) {
            if let ty::Array(of, _) = *ty.kind()
                && let Some(len) = self.several(*ty)
                && self.parameter(*ty).is_err()
                && self.parameter(of).is_ok()
            {
                arrays.push((types.len(), len));
                types.extend((0..len).map(|_| of));
                let named = |i| if len == 1 { name.clone() } else { format!("{name}_{i}") };
                all.extend((0..len).map(named));
            } else {
                types.push(*ty);
                all.push(name);
            }
        }
        types.push(signature.output());
        (ty::FnSig { inputs_and_output: self.tcx.mk_type_list(&types), ..signature }, all, arrays)
    }

    /// The signature of a method of what the exposed pointer `owner` leads to, as one of the pointer: with that as `self`. And
    /// what the wrapper puts in front of it to get there.
    fn through_pointer(
        &self,
        owner: &ExposedType,
        item: DefId,
        signature: ty::FnSig<'tcx>,
    ) -> Result<(ty::FnSig<'tcx>, &'static str), String> {
        let tcx = self.tcx;
        let named = |of| ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(of));
        let args = erased::arguments(tcx, owner.named(), |_| erased::WORDS, |p| named(p.def_id).into());
        let own = tcx.type_of(owner.named()).instantiate(tcx, args);
        let (first, rest) = signature.inputs().split_first().expect("a method has a `self`");
        let is_same = |a, b| self.erased(a) == self.erased(b);
        let (lifetime, mutability) = match *first.kind() {
            ty::Ref(lifetime, to, mutability) if is_same(to, owner.behind(own)) => (lifetime, mutability),
            // The pointer itself, or a borrow of it.
            _ if is_same(*first, own) || is_same(first.builtin_deref(true).unwrap_or(*first), own) => {
                return Ok((signature, ""));
            }
            _ => return Err(format!("its `self` is `{first}`")),
        };
        let with = |signature: ty::FnSig<'tcx>, first, rest: &[Ty<'tcx>]| {
            let types: Vec<_> = [first].into_iter().chain(rest.iter().copied()).chain([signature.output()]).collect();
            ty::FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature }
        };
        match (owner.pointer, *own.kind()) {
            (Some(Pointer::Ref), _) if mutability.is_mut() => Err("it needs a `&mut`".into()),
            // What it borrows stays there as long as what the pointer borrows, which outlives the pointer.
            (_, ty::Ref(outer, _, ty::Mutability::Not)) => {
                let signature = ty::fold_regions(tcx, signature, |r, _| if r == lifetime { outer } else { r });
                let for_call = ty::Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(u32::MAX));
                Ok((with(signature, Ty::new_imm_ref(tcx, for_call, own), &signature.inputs()[1..]), "&**"))
            }
            _ => {
                let through = if mutability.is_mut() { "&mut **" } else { "&**" };
                Ok((with(signature, Ty::new_ref(tcx, lifetime, own, mutability), rest), through))
            }
        }
    }

    fn parameter(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        const HOLDS_MORE: &str =
            "holds an object, a borrow or a value of a type parameter, which only a result can do";
        const COPIED: &str = "borrows what crosses as a copy: take the value without the `&`";
        if is_list_of_texts(ty) {
            return Ok(Shape::Nested(Nested {
                data: Data::List { of: Box::new(Data::String), flat: false },
                source: "rt::vec::Vec<rt::string::String>".into(),
                passed: Passed::AsTexts,
                is_deep: false,
            }));
        }
        let shape = self.shape(ty)?;
        if let Some(part) = self.only_given(ty) {
            let why = format!(
                "crosses to Blood only, as Rust cannot make a `{part}` from what stands for it: that needs an \
                 `impl From<..> for {part}`"
            );
            return Err(Refusal { ty, why: why.into() });
        }
        let some = match &shape {
            Shape::Plain(Plain { kind: PlainKind::Option, variants }) => Some(&variants[1].fields[0].shape),
            _ => None,
        };
        let why = match &shape {
            // Rust gets texts and lists of its own.
            Shape::String | Shape::Vec(_) => return Ok(shape),
            _ if matches!(some, Some(Shape::Nested(_))) => COPIED,
            shape if shape.optional().is_some() => match shape.optional() {
                Some(Shape::Slice { mutable: true, .. } | Shape::Ref { mutable: true, .. }) => {
                    "holds a `&mut`, and Blood lends nothing to be changed inside an `Option`"
                }
                Some(Shape::Ref { to, .. }) if !matches!(**to, Shape::Object(_)) => COPIED,
                _ => return Ok(shape.clone()),
            },
            Shape::Ref { to, .. } if matches!(**to, Shape::Object(_)) => return Ok(shape),
            Shape::Ref { mutable: false, to } if matches!(**to, Shape::Value { .. }) => return Ok(shape),
            Shape::Ref { to, .. } if matches!(**to, Shape::Str | Shape::Slice { .. }) => {
                "borrows a borrow: take it without the first `&`"
            }
            // Rust changes a copy, and Blood gets that back.
            shape if shape.changed_buffer().is_some() => return Ok(shape.clone()),
            Shape::Ref { mutable, to } if matches!(**to, Shape::Values { .. }) => {
                if *mutable {
                    return Ok(shape);
                }
                "is a list that Rust only reads: take a `&[T]`"
            }
            Shape::Ref { to, .. } if matches!(**to, Shape::Rows(_)) => {
                "is a list of copies, which Blood gives away: take it by value"
            }
            Shape::Ref { mutable: true, .. } => CHANGES_A_COPY,
            Shape::Ref { to, .. } if to.holds_element() => return Ok(shape),
            // Next to a value of Blood's, its own text or list crosses as a copy of it.
            shape if shape.owns_buffer() && shape.holds_element() && is_given(shape) => return Ok(shape.clone()),
            shape if shape.owns_buffer() => {
                let (value, passed) = match *ty.kind() {
                    ty::Ref(_, to, _) => (to, Passed::ByRef),
                    _ => (ty, Passed::ByValue),
                };
                match self.data_type(value) {
                    Ok(data) => return Ok(self.nested(value, data, passed)),
                    Err(_) => HOLDS_MORE,
                }
            }
            Shape::Plain(_) if self.plain(ty).is_none() => HOLDS_MORE,
            Shape::Ref { .. } if self.plain(ty.peel_refs()).is_none() => HOLDS_MORE,
            _ => return Ok(shape),
        };
        Err(Refusal { ty, why: why.into() })
    }

    /// The variants of the enum `ty`, which is the object `owner`, each with what it holds.
    fn parts(&self, ty: Ty<'tcx>, owner: &ExposedType) -> Result<Shape, Refusal<'tcx>> {
        let tcx = self.tcx;
        let refuse = |why: String| Err(Refusal { ty, why: why.into() });
        let ty::Adt(adt, args) = *ty.kind() else { unreachable!("an enum") };
        let name = format!("{}Variant", owner.name);
        if self.types.iter().any(|t| t.name.as_str() == name) {
            return refuse(format!("needs the name `{name}` in Blood for its variants, which another type has"));
        }
        let mut variants = Vec::new();
        for variant in adt.variants() {
            let of = variant.ident(tcx);
            if variant.is_field_list_non_exhaustive() {
                return refuse(format!("may get more fields in `{of}`, as the crate says"));
            }
            let mut fields = Vec::new();
            for field in &variant.fields {
                let part = generic::normalized(tcx, adt.did(), field.ty(tcx, args));
                let shape = self.result(part).map_err(|Refusal { ty: part, why }| {
                    let why = format!("holds a `{part}` in `{of}`, which {why}");
                    Refusal { ty, why: why.into() }
                })?;
                if shape.lent_mut().is_some() {
                    return refuse(format!("holds the `&mut` `{part}` in `{of}`, which crosses alone or in an `Option`"));
                }
                if let Shape::Nested(_) = shape.optional().unwrap_or(&shape) {
                    return refuse(format!("holds a `{part}` in `{of}`, which is data of any size"));
                }
                fields.push(Field { name: field.name.to_string(), ident: field.ident(tcx).to_string(), shape });
            }
            let path = format!("{}::{of}", self.paths[&owner.named()]);
            variants.push(Variant { name: variant.name.to_string(), path, fields });
        }
        Ok(Shape::Plain(Plain { kind: PlainKind::Parts(name), variants }))
    }

    /// What crosses for a result, which can borrow.
    fn result(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let shape = self.shape(ty)?;
        let refuse = |why: &'static str| Err(Refusal { ty, why: why.into() });
        match (&shape, ty.kind()) {
            (Shape::Plain(Plain { kind: PlainKind::Option, .. }), ty::Adt(_, args)) => {
                Ok(option(self.result(args.type_at(0))?))
            }
            // One that borrows. Plain data is fine as it is.
            (Shape::Plain(Plain { kind: PlainKind::Tuple, .. }), ty::Tuple(parts))
                if self.plain(ty).is_none() =>
            {
                let part = |of: Ty<'tcx>| {
                    let shape = self.result(of)?;
                    let why = if shape.lent_mut().is_some() {
                        "is `&mut`, which crosses alone or in an `Option`: return it without the tuple"
                    } else if let Shape::Nested(_) = shape.optional().unwrap_or(&shape) {
                        "is data of any size next to a borrow: return the two from functions of their own"
                    } else {
                        return Ok(shape);
                    };
                    let why = format!("holds a `{of}`, which {why}");
                    Err(Refusal { ty, why: why.into() })
                };
                Ok(tuple(parts.iter().map(part).collect::<Result<_, _>>()?))
            }
            (Shape::Plain(Plain { kind: PlainKind::Several, variants }), &ty::Array(of, _)) => {
                let shape = self.result(of)?;
                let some = shape.optional().unwrap_or(&shape);
                let of_objects = shape.lent_mut().is_some() && variants[0].fields.len() > 1;
                if of_objects || matches!(some, Shape::Nested(_)) {
                    let why = format!("holds a `{of}`, which can be no part of an array for Blood");
                    return Err(Refusal { ty, why: why.into() });
                }
                Ok(plain_parts(PlainKind::Several, vec![shape; variants[0].fields.len()]))
            }
            // Blood gets a type of its own for a borrowed object: `TRef`, or `TMut`.
            (Shape::Ref { mutable: true, to }, _) if matches!(&**to, Shape::Object(object) if object.drop_symbol.is_some()) => {
                Ok(shape)
            }
            // And one for a value of its own that it may change: `Place<T>`.
            (Shape::Ref { mutable: true, to }, _) if matches!(**to, Shape::Element { .. }) => Ok(shape),
            // And one for many of them, or of numbers and the like: `Places<T>`.
            (Shape::Slice { mutable: true, .. }, _) => Ok(shape),
            (Shape::Ref { mutable: true, .. }, _) => refuse(
                "is `&mut`, and of what Rust lends, Blood can change in place an object that is not `Copy`, and \
                 the elements of a slice: offer a function that changes it",
            ),
            (Shape::Ref { to, .. }, &ty::Ref(_, of, _)) => match &**to {
                Shape::Element { .. } => Ok(shape),
                Shape::Values { number, name } => {
                    let element = Box::new(Shape::Element { number: *number, name: name.clone() });
                    Ok(Shape::Slice { mutable: false, element })
                }
                to if to.holds_element() => {
                    refuse("holds a value of Blood that stays in Rust: return a `&` of that value itself")
                }
                Shape::Object(object) if object.drop_symbol.is_some() => Ok(shape),
                Shape::String => Ok(Shape::Str),
                Shape::Cow(owned) if matches!(**owned, Shape::String) => Ok(Shape::Str),
                Shape::Vec(_) | Shape::Cow(_) => {
                    let ty::Adt(_, args) = of.kind() else { unreachable!("a `Vec` or a `Cow` is one") };
                    let of = args.types().next().expect("the elements, or a slice of them");
                    let of = if let ty::Slice(element) = *of.kind() { element } else { of };
                    Ok(Shape::Slice { mutable: false, element: Box::new(self.element(of)?) })
                }
                to if to.has_value() => refuse("is a borrow of a copy: return the value without the `&`"),
                to if !to.owns_buffer() => {
                    let copied = self.result(of)?;
                    if copied.lent_mut().is_some() || copied.opaque().is_some_and(|o| o.drop_symbol.is_some())
                    {
                        return refuse(
                            "holds an object or a `&mut` that stays in Rust: return a `&` of the object",
                        );
                    }
                    Ok(Shape::Copied(Box::new(copied)))
                }
                _ => refuse(STAYS),
            },
            (Shape::Nested(Nested { passed: Passed::ByRef | Passed::AsSlice | Passed::AsTexts, .. }), _) => refuse(STAYS),
            _ => Ok(shape),
        }
    }

    /// `Option<T>` and `E` for an `Option<Result<T, E>>` that cannot cross as data: a stream or a set of tasks gives
    /// those.
    fn turned(&self, ty: Ty<'tcx>) -> Option<(Ty<'tcx>, Ty<'tcx>)> {
        let ty::Adt(option, args) = *ty.kind() else { return None };
        let ty::Adt(result, of) = *args.types().next()?.kind() else { return None };
        if !self.is_option(option) || !self.is_result(result) || self.result(ty).is_ok() {
            return None;
        }
        let some = Ty::new_adt(self.tcx, option, self.tcx.mk_args(&[of.type_at(0).into()]));
        Some((some, of.type_at(1)))
    }

    /// The error `ty` of the function `item`: plain data, or else its text.
    fn error_type(&self, item: DefId, ty: Ty<'tcx>) -> Result<Shape, String> {
        let tcx = self.tcx;
        let env = TypingEnv::non_body_analysis(tcx, item);
        // Whatever a result can be, if it is a value of its own and more than a text.
        if let Ok(shape) = self.result(ty)
            && !shape.borrows()
            && !self.data_type(ty).is_ok_and(|data| data.is_text())
        {
            return Ok(shape);
        }
        let mut unexposed = Vec::new();
        match (self.data(ty, &mut unexposed), unexposed.first()) {
            (None | Some(Shape::String | Shape::Cow(_)), _) | (_, None) => {}
            (Some(Shape::Plain(Plain { kind: PlainKind::Tuple | PlainKind::Array, .. })), _) => {}
            (Some(_), Some(part)) => {
                let part_path = tcx.def_path_str(part);
                let how = self.how_to_expose(*part);
                return Err(format!("the error `{ty}` is plain data, but `{part_path}` {how}"));
            }
        }

        let named = self.named_error(ty);
        // A generic one can have a name for other parameters, which leaves it unnamed with these.
        let is_named = |item| !tcx.generics_of(item).requires_monomorphization(tcx) || self.result(ty).is_ok();
        if named.is_some_and(|item| self.exposed(item).is_some() && is_named(item)) {
            return Err(format!(
                "the error `{ty}` borrows, and an error can only be a value of its own: remove its mark, and Blood \
                 gets its text"
            ));
        }
        let simple = named.map_or("Message".into(), |item| tcx.item_name(item).to_string());
        let instead = "return another error, such as a `String`";
        let clash = |name: &str| match self.messages.get(name) {
            Some((other, function)) if *other != named => {
                Some((format!("the error of `{function}`"), format!("{instead}, from one of the two")))
            }
            _ => self.types.iter().find(|t| t.name.as_str() == name).map(|t| {
                let how = self.another_name(t).unwrap_or(format!("rename `{name}`"));
                (format!("`{}`", tcx.def_path_str(t.item)), format!("{how}, or {instead}"))
            }),
        };
        // `watch::error::SendError` next to `mpsc::error::SendError` is `WatchSendError`.
        let is_taken = |name: &str| {
            self.messages.get(name).is_some_and(|(other, _)| *other != named)
                || self.types.iter().any(|t| t.name.as_str() == name)
        };
        let longer = named.filter(|_| is_taken(&simple)).and_then(|item| self.with_module(item));
        let name = longer.filter(|name| !is_taken(name)).unwrap_or(simple);
        if let Some((other, how)) = clash(&name) {
            return Err(format!(
                "the error `{ty}` crosses as its text under the name `{name}`, which {other} has already: {how}"
            ));
        }

        let implements = |name| {
            let item = tcx.get_diagnostic_item(name).expect("a trait of the standard library");
            generic::implements(tcx, env, item, ty).then_some(item)
        };
        let has_display = implements(sym::Display).is_some();
        // An error comes from a function that need not have asked for the text of its values.
        let text = implements(sym::Display).or(implements(sym::Debug));
        if text.is_some_and(|of| erased::shows_values(tcx, of, ty)) {
            return Err(format!(
                "the text of the error `{ty}` has that of a value of Blood in it, which this value need not have: \
                 return an error without the value"
            ));
        }
        if text.is_none() {
            return Err(format!(
                "the error `{ty}` is not plain data, and it has no text either: implement `Display` or `Debug`, \
                 for every lifetime"
            ));
        }
        Ok(Shape::Message { name, has_display })
    }

    /// The name of `item` after the one of its module, if that says something: many a module is called `error`.
    fn with_module(&self, item: DefId) -> Option<String> {
        let tcx = self.tcx;
        let modules = std::iter::successors(tcx.opt_parent(item), |of| tcx.opt_parent(*of));
        let module = modules
            .filter_map(|of| tcx.opt_item_name(of))
            .find(|name| !matches!(name.as_str(), "error" | "errors" | "err"))?;
        let words = module.as_str().split('_').filter(|word| !word.is_empty());
        let capital = |word: &str| {
            let mut rest = word.chars();
            rest.next().into_iter().flat_map(char::to_uppercase).chain(rest).collect::<String>()
        };
        Some(words.map(capital).collect::<String>() + tcx.item_name(item).as_str())
    }

    /// The type that gives an error its name, if it has one that says something about the error.
    fn named_error(&self, ty: Ty<'tcx>) -> Option<DefId> {
        let adt = ty.ty_adt_def()?;
        let is_wrapper = adt.is_box() || self.is_string(adt) || self.is_vec(adt) || self.is_option(adt);
        (!is_wrapper).then_some(adt.did())
    }
}

/// The type at `path` as the wrappers write it, with these numbers of parameters.
fn object_path(path: &str, lifetimes: usize, of: &[usize]) -> String {
    let arguments: Vec<_> = vec!["'static".to_string(); lifetimes]
        .into_iter()
        .chain(of.iter().map(|p| erased::path(*p)))
        .collect();
    if arguments.is_empty() { path.into() } else { format!("{path}<{}>", arguments.join(", ")) }
}

/// The name in Blood of a type that the crate defines.
fn type_name(shape: &Shape) -> Option<String> {
    match shape {
        Shape::Object(Object { name, .. })
        | Shape::Message { name, .. }
        | Shape::Definition(Definition { name, .. })
        | Shape::Plain(Plain { kind: PlainKind::Struct(name) | PlainKind::Enum(name), .. }) => {
            Some(name.clone())
        }
        _ => None,
    }
}

/// The name of a type that crosses as one word.
fn scalar(ty: Ty<'_>) -> Option<&'static str> {
    match *ty.kind() {
        ty::Bool => Some("bool"),
        ty::Int(int) if int != ty::IntTy::I128 => Some(int.name_str()),
        ty::Uint(uint) if uint != ty::UintTy::U128 => Some(uint.name_str()),
        ty::Float(float @ (ty::FloatTy::F32 | ty::FloatTy::F64)) => Some(float.name_str()),
        _ => None,
    }
}

/// Whether a value of this scalar is not in Blood's memory what it is in Rust's.
pub fn is_loose(scalar: &str) -> bool {
    matches!(scalar, "char" | "duration")
}

/// How the wrappers write a type without a path: a number, a text, a value of Blood, or several of them.
fn spelled<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<String> {
    if let Some(number) = erased::parameter(tcx, ty) {
        return Some(erased::path(number));
    }
    match *ty.kind() {
        ty::Slice(of) => Some(format!("[{}]", spelled(tcx, of)?)),
        ty::Str => Some("str".into()),
        _ if ty.is_primitive() => Some(ty.to_string()),
        _ => None,
    }
}

/// How many parts a tuple may have: as many as Blood's standard library can compare.
const TUPLES: std::ops::RangeInclusive<usize> = 2..=4;

/// An array of more words than this crosses as a stream.
const ARRAY_WORDS: u64 = 32;

/// Whether Blood can move all parts of the value into words.
fn is_given(shape: &Shape) -> bool {
    match shape {
        Shape::Scalar(_) | Shape::Element { .. } | Shape::Values { .. } | Shape::String | Shape::Vec(_) => true,
        Shape::Rows(of) => is_given(of),
        Shape::Plain(plain) => plain.variants.iter().flat_map(|v| &v.fields).all(|f| is_given(&f.shape)),
        _ => false,
    }
}

/// `core::ops::Bound`, where a range starts or ends. The compiler has no name of its own for it, but for the trait that
/// stands next to it.
fn bound_type(tcx: TyCtxt<'_>) -> Option<DefId> {
    let module = tcx.opt_parent(tcx.get_diagnostic_item(sym::RangeBounds)?)?;
    let all = tcx.module_children(module).iter().filter_map(|child| child.res.opt_def_id());
    all.into_iter().find(|item| tcx.opt_item_name(*item).is_some_and(|name| name.as_str() == "Bound"))
}

fn tuple(parts: Vec<Shape>) -> Shape {
    plain_parts(PlainKind::Tuple, parts)
}

/// A plain value whose fields have positions, but no path.
fn plain_parts(kind: PlainKind, parts: Vec<Shape>) -> Shape {
    let field = |(i, shape): (usize, Shape)| Field { name: i.to_string(), ident: i.to_string(), shape };
    let fields = parts.into_iter().enumerate().map(field).collect();
    Shape::Plain(Plain { kind, variants: vec![Variant { name: String::new(), path: String::new(), fields }] })
}

fn option(some: Shape) -> Shape {
    let variant = |name: &str, fields| Variant {
        name: name.into(),
        path: format!("rt::option::Option::{name}"),
        fields,
    };
    let some = Field { name: "0".into(), ident: "0".into(), shape: some };
    Shape::Plain(Plain {
        kind: PlainKind::Option,
        variants: vec![variant("None", Vec::new()), variant("Some", vec![some])],
    })
}

/// Whether it is `&[&str]`. Blood's texts are owned, so the wrapper borrows from each.
fn is_list_of_texts(ty: Ty<'_>) -> bool {
    let lent = |ty: Ty<'_>| matches!(ty.kind(), ty::Ref(_, _, mutability) if mutability.is_not());
    let list = ty.peel_refs();
    lent(ty) && matches!(ty.kind(), ty::Ref(_, to, _) if *to == list) && matches!(list.kind(), ty::Slice(of) if lent(*of)
        && matches!(of.kind(), ty::Ref(_, to, _) if to.is_str()))
}
