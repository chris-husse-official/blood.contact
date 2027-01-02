//! The description of the crate: its types, its functions, and what was left out.

use super::shape::{Object, Plain, PlainKind, Shape};
use super::{Definition, Foreign};
use crate::borrows::{Keep, Source};
use crate::erased::Parameter;
use crate::kinds::array::take::Joined;
use crate::kinds::serde::take::{Serde, Value};
use crate::kinds::own_trait::OwnTrait;
use crate::kinds::pin::make::Around;
use crate::kinds::poll::take::Polled;
use crate::parcel;
use std::collections::BTreeSet;
use rustc_hir::def_id::DefId;
use rustc_span::Symbol;
use std::collections::HashSet;

pub struct Crate {
    pub name: String,
    pub target: String,
    /// Each is a [`Shape::Plain`], a [`Shape::Object`], a [`Shape::Message`] or a [`Shape::Definition`].
    pub types: Vec<Shape>,
    pub functions: Vec<Function>,
    /// What moves values between Rust and a closure of Blood's: see [`crate::kinds::closure`].
    pub helpers: Vec<Function>,
    /// Whether a buffer of scalars is a block of `malloc`, which `free` can end. Rust's own allocator uses
    /// `malloc` on every Unix, and on wasm; elsewhere, or if a crate brings a `#[global_allocator]`, nobody knows.
    pub uses_malloc: bool,
    /// Rust's own allocator for this target is not `malloc`, so the wrappers bring one that is.
    pub needs_allocator: bool,
    /// The crate brings an allocator on wasm, where that takes its pages from the same memory as Blood's.
    pub shares_memory: bool,
    /// A panic unwinds on wasm. It does only with a `std` that was built for it.
    pub throws: bool,
    /// The symbols of statics that the linker has to find without being asked for them: see [`crate::registered`].
    pub registered: Vec<String>,
    /// Every struct and enum that a stream can hold.
    pub data: Vec<Definition>,
    /// The types of other crates that the streams need an implementation for.
    pub foreign: Vec<Foreign>,
    pub skipped: Vec<Skipped>,
    /// Only for an import: what a method in an `impl` of a trait is called, as in [`Skipped::item`], whether it is there or not.
    pub offered: Vec<(DefId, String)>,
    /// For functions that take or give any value of Blood's.
    pub serde: Serde,
    /// The numbers that the generic types are compiled for: see [`crate::kinds::exact`].
    pub exact: Vec<usize>,
    /// How many types of Blood are told apart, if the crate asks for that: see [`crate::kinds::apart`].
    pub apart: Option<usize>,
    /// The path of the function that gets a thread ready for calls that are not `async`.
    pub enter: Option<String>,
    /// The traits that types of Blood implement.
    pub own_traits: Vec<OwnTrait>,
    /// Whether the crate implements a trait for values of Blood itself: see [`crate::erased::implements`].
    pub implements: bool,
    /// Whether such an `impl` can use serde, which the crate names as a dependency then.
    pub implements_with_serde: bool,
}

impl Crate {
    /// Whether any value crosses as a stream.
    pub fn uses_streams(&self) -> bool {
        self.shapes().any(Shape::has_stream)
    }

    /// What one crate of an import has of it, `by` its name there. The symbols that all share stay those of the library.
    pub fn only(&self, by: &str) -> Crate {
        let is_own = |name: &str| name.split_once('.').is_some_and(|(krate, _)| krate == by);
        let is_own_type = |shape: &&Shape| match shape {
            Shape::Object(Object { name, .. }) | Shape::Message { name, .. } | Shape::Definition(Definition { name, .. }) => {
                is_own(name)
            }
            Shape::Plain(Plain { kind: PlainKind::Struct(name) | PlainKind::Enum(name), .. }) => is_own(name),
            _ => false,
        };
        let functions = self.functions.iter().filter(|f| is_own(f.owner.as_ref().unwrap_or(&f.name)));
        let functions: Vec<Function> = functions.cloned().collect();
        let used: HashSet<&str> = functions.iter().flat_map(Function::helpers).collect();
        let helpers = self.helpers.iter().filter(|helper| used.contains(&*helper.symbol)).cloned().collect();
        let asks_serde = functions.iter().any(|f| !f.generics.is_empty());
        let mut only = Crate {
            name: self.name.clone(),
            target: self.target.clone(),
            types: self.types.iter().filter(is_own_type).cloned().collect(),
            functions,
            helpers,
            data: self.data.clone(),
            foreign: self.foreign.clone(),
            skipped: self.skipped.iter().filter(|one| is_own(&one.item)).cloned().collect(),
            offered: Vec::new(),
            serde: None,
            exact: self.exact.clone(),
            enter: self.enter.clone(),
            registered: self.registered.clone(),
            own_traits: Vec::new(),
            ..*self
        };
        if asks_serde || only.keeps_serde_values() {
            only.serde = self.serde.clone();
        }
        if !only.elements().any(|element| element.is_exact) {
            only.exact.clear();
        }
        only
    }

    /// Every shape that crosses in a call, in either direction.
    pub fn shapes(&self) -> impl Iterator<Item = &Shape> {
        let functions = self.functions.iter().chain(&self.helpers);
        functions.flat_map(|f| {
            let of_closures = f.parameters.iter().filter_map(|(_, shape)| match shape {
                Shape::Closure(closure) => Some(closure.parameters.iter().map(|p| &p.shape)),
                _ => None,
            });
            let own = f.parameters.iter().map(|(_, shape)| shape).chain([&f.result]).chain(&f.error);
            own.chain(of_closures.flatten())
        }).chain(self.own_traits.iter().flat_map(OwnTrait::handed))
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
        self.implements_with_serde || self.elements().any(|e| e.uses_serde())
    }

    /// Says of each type and value of data whether it can hold itself.
    pub(super) fn find_recursive(&mut self) {
        let (recursive, holders) = parcel::recursive(&self.data);
        self.data.iter_mut().for_each(|d| d.is_recursive = recursive.contains(&d.name));
        let look_at = |shape: &mut Shape| {
            for nested in shape.streams_mut() {
                let mut names = HashSet::new();
                nested.data.names(&mut names);
                nested.is_deep = names.iter().any(|name| holders.contains(*name));
            }
        };
        self.own_traits.iter_mut().flat_map(|of| &mut of.functions).flat_map(|f| f.calls.shapes()).for_each(look_at);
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
        self.shapes().any(Shape::has_deep_stream).then(|| format!("__blood_{}__0stack", self.name))
    }

    /// The wrapper that gives a type of Blood its number: see [`crate::kinds::apart`].
    pub fn number_symbol(&self) -> String {
        format!("__blood_{}__0number", self.name)
    }

    /// The wrapper that frees the buffers of a result. No function has such a name.
    pub fn release_symbol(&self) -> String {
        format!("__blood_{}__0release", self.name)
    }
}

/// A public method of an exposed type that Blood does not get, or a type whose public fields it does not get.
#[derive(Clone)]
pub struct Skipped {
    /// `Type::method` or `Type`, by the type's name in Blood
    pub item: String,
    pub reason: String,
    /// The path in Blood at which the same item is there. Only for an import.
    pub instead: Option<String>,
    /// The methods that a trait as the `item` speaks for: `Type::Iterator` for `map` and `filter`. Only for an import.
    pub methods: Vec<Symbol>,
}

impl Skipped {
    pub fn new(item: String, reason: String) -> Self {
        Skipped { item, reason, instead: None, methods: Vec::new() }
    }
}

#[derive(Clone)]
pub struct Function {
    pub owner: Option<String>,
    pub name: String,
    pub path: String,
    pub symbol: String,
    /// A second wrapper for a `&mut self` method, if Rust lends such objects as `&mut`: see [`Shape::lent_mut`].
    pub lent_symbol: Option<String>,
    /// The other parameters that are a `&mut` of such an object, by their numbers. Blood passes where it is.
    pub by_place: BTreeSet<usize>,
    /// The types that Blood fills in.
    pub generics: Vec<Value>,
    pub parameters: Vec<(String, Shape)>,
    /// The result, or `T` of a `Result<T, E>`.
    pub result: Shape,
    pub error: Option<Shape>,
    /// What each lifetime in the result comes from, in the order in which they stand in it. None: `'static`.
    pub borrows: Vec<Vec<Source>>,
    /// What the arguments may hold after the call that they did not before.
    pub keeps: Vec<Keep>,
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
    /// What the wrapper writes around the arguments that are pinned, by their numbers without a `Context`: see [`crate::kinds::pin`].
    pub pinned: Vec<(usize, Around)>,
    /// For a function that is asked until it is ready: see [`crate::kinds::poll`].
    pub polled: Option<Polled>,
    /// The arguments that are one array or one tuple.
    pub joined: Vec<Joined>,
    /// The parameters that Rust may keep for as long as the program runs: see [`crate::kinds::forever`].
    pub for_ever: Vec<usize>,
    /// The parameters for which Blood has a struct of the driver's own, each with what gets to the value in it: see
    /// [`crate::kinds::object::dynamic`].
    pub unwrapped: Vec<(usize, &'static str)>,
    /// The parameters that are described without a `&`, each with what puts it back: see [`crate::kinds::twice`].
    pub behind: Vec<(usize, String, &'static str)>,
    pub care: Care,
}

/// What a call of a function asks for besides its arguments.
#[derive(Clone, Default)]
pub struct Care {
    /// Whether only the caller can know that the call is sound. In Blood it needs `std.Unsafe` then.
    pub is_unsafe: bool,
    /// What the processor has to have, as Rust calls it, and the macro that finds out.
    pub features: Option<(&'static str, Vec<String>)>,
}

impl Function {
    /// Whether any argument crosses as a stream. Those of one call share one.
    pub fn takes_a_stream(&self) -> bool {
        self.parameters.iter().any(|(_, shape)| shape.sent_stream().is_some())
    }

    /// Whether the result, or the error, crosses as one, or what comes back of an argument.
    pub fn gives_a_stream(&self) -> bool {
        let is_changed = |shape: &Shape| shape.changed_data().is_some_and(Shape::has_stream);
        if self.parameters.iter().any(|(_, shape)| is_changed(shape)) {
            return true;
        }
        [&self.result].into_iter().chain(&self.error).any(|shape| shape.has_stream())
    }

    /// What Rust hands to Blood: the result or the error, and what it passes to closures.
    pub fn handed(&self) -> impl Iterator<Item = &Shape> {
        let closures = self.parameters.iter().filter_map(|(_, shape)| match shape {
            Shape::Closure(closure) => Some(&closure.parameters),
            _ => None,
        });
        closures.flatten().map(|given| &given.shape).chain([&self.result]).chain(&self.error)
    }

    /// The symbols of the helpers that its closures have: see [`crate::kinds::closure::helpers`].
    pub fn helpers(&self) -> Vec<&str> {
        let closures = self.parameters.iter().filter_map(|(_, shape)| match shape {
            Shape::Closure(closure) => Some(closure),
            _ => None,
        });
        closures.flat_map(|closure| closure.helpers()).collect()
    }

    pub fn takes_a_closure(&self) -> bool {
        self.parameters.iter().any(|(_, shape)| matches!(shape, Shape::Closure(_)))
    }

    /// Whether any argument is of a type that can hold itself.
    pub fn takes_deep_data(&self) -> bool {
        self.parameters.iter().any(|(_, shape)| shape.sent_stream().is_some_and(|nested| nested.is_deep))
    }
}

#[derive(Clone)]
pub struct Awaited {
    /// The path of the function that runs the future to its end.
    pub block_on: String,
    /// Whether the crate has operations that go on only while their thread waits, for this call too.
    pub with_local: bool,
    pub start: Option<Start>,
}

/// The other way to call such a function: the future goes on by itself while Blood does something else.
#[derive(Clone)]
pub struct Start {
    /// The path of the function that hands a future to the runtime.
    pub spawn: String,
    /// The type of the operation in Blood.
    pub type_name: String,
    /// The wrapper that starts it, and the one that waits for its result.
    pub symbol: String,
    pub wait: String,
    /// The parameters that the operation borrows until it has ended, or that borrow themselves. Its result may borrow from
    /// these, and also from a `&mut` among them.
    pub lent: Vec<usize>,
    /// The ones that it may change until then, an object or a slice: Blood gives each away, and gets it back at the end.
    /// The operation has copies of all others.
    pub taken: Vec<usize>,
    /// Whether it stays on the thread that has started it, as something in it is not `Send`.
    pub local: bool,
    /// The closures that a call lends, and that the operation has.
    pub kept: Vec<usize>,
}
