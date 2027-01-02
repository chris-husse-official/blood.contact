//! What the consumer crate exposes: describes each marked item, or refuses it.
//!
//! - [`collect`] has the order of all steps, and gives the description of the crate: a [`Crate`], which holds no compiler
//!   types, so it outlives the analysis run. What it knows on the way is in the [`Collector`].
//! - A type is described in `types`, its methods in `methods` with the help of `instances`, a free function in
//!   `free`. Each function goes through the steps of `function`.
//! - How a value crosses is a [`Shape`], the closed list of all kinds. `recognise` says which kind a type is, and `positions`
//!   what may stand where. Both only ask the module of the kind, in [`crate::kinds`].
//! - What is about a whole function or container and not about a kind: `borrowed`, `elements` and `leads` (bounds), `chosen`
//!   and `fills` (type arguments), `names` and `paths`.

mod behind;
mod absent;
mod borrowed;
pub mod callable;
mod chosen;
mod collector;
pub mod constant;
mod description;
mod elements;
mod fills;
mod for_std;
mod free;
pub mod function;
mod gives;
mod instances;
mod leads;
mod like;
mod methods;
pub mod names;
mod parameters;
mod paths;
mod positions;
mod receiver;
pub mod recognise;
mod refusal;
mod shape;
mod types;
mod unnamed;

pub use self::callable::check_stable;
pub use self::chosen::Choice;
pub use self::collector::{Collector, Refused};
pub use self::description::{Awaited, Care, Crate, Function, Skipped, Start};
pub use self::instances::{Has, snake};
pub use self::methods::is_internal;
pub use self::paths::{last, name_here, object_path, path_in, path_of, paths_from_root, with_module};
pub use self::refusal::*;
pub use self::shape::{ErrorText, Field, Object, Plain, PlainKind, Shape, Variant, plain_parts};
pub use crate::kinds::data::{Data, Definition, Foreign, Nested, Passed};
pub use crate::kinds::scalar::take::{is_loose, scalar};
pub use crate::kinds::serde::take::Value;

use crate::erased;
use crate::given::Added;
use crate::kinds::{apart, closure, data, exact, object, operation, outcome, own_trait};
use crate::marks::{self, ExposedType, Marked};
use rustc_ast::expand::allocator::AllocatorKind;
use rustc_hir::def_id::{DefId, LOCAL_CRATE};
use rustc_middle::ty::TyCtxt;
use rustc_target::spec::{Os, PanicStrategy};
use std::collections::HashMap;

/// Describes the crate. Everything that cannot cross is reported as a compile error, or as skipped if the
/// mark allows that.
///
/// The error is the source of the types that functions give and that have no name yet, beside those in `given`: see
/// [`crate::given`].
pub fn collect(tcx: TyCtxt<'_>, given: &Added) -> Result<Crate, Added> {
    own_trait::take::find(tcx);
    // In this order because each step relies on what the one before has checked.
    let implements = erased::implements(tcx);
    let mut marked = marks::collect(tcx);
    tcx.dcx().abort_if_errors();
    let mut paths = paths_from_root(tcx);
    let generic_data = add_reached_types(tcx, &mut marked, &mut paths);
    tcx.dcx().abort_if_errors();
    let collector = Collector::new(tcx, paths, &marked, generic_data);
    match describe(collector, &marked, given) {
        Ok(krate) => Ok(Crate { implements, ..krate }),
        Err(Stopped::Unnamed(more)) => Err(more),
        Err(Stopped::Refused(_)) => unreachable!("only an import goes on with refused types"),
    }
}

/// Why nothing is described yet.
pub enum Stopped {
    /// Only for an import.
    Refused(Refused),
    /// There are types that have no name yet. Only for a bridge.
    Unnamed(Added),
}

impl From<Refused> for Stopped {
    fn from(refused: Refused) -> Self {
        Stopped::Refused(refused)
    }
}

/// Describes what is marked. For a bridge, everything that is refused is a compile error, and the process ends. For an import,
/// the functions that are refused are skipped, and if a type is, nothing is described. `given` are the types that the driver
/// has named in the crate.
pub fn describe<'tcx>(mut collector: Collector<'_, 'tcx>, marked: &Marked, given: &Added) -> Result<Crate, Stopped> {
    collector.check_runtime(marked);
    collector.check_stand_ins();
    collector.check_with(&marked.types, &marked.functions);
    // In this order because each step relies on what the one before has checked.
    marked.types.iter().enumerate().for_each(|(i, _)| collector.check_type(i));
    collector.stop_if_refused()?;
    collector.find_open_data();
    marked.types.iter().for_each(|t| collector.set_elements(t));
    collector.stop_if_refused()?;
    // An import has no source that names could be written into.
    if collector.import.is_none()
        && let Some(more) = collector.without_a_name(given, &marked.bare)
    {
        return Err(Stopped::Unnamed(more));
    }
    collector.find_takers();
    let mut types: Vec<_> = marked.types.iter().filter_map(|t| collector.exposed_type(t)).collect();
    collector.stop_if_refused()?;
    let own_traits = collector.own_traits();
    let mut functions = Vec::new();
    for t in &marked.types {
        functions.extend(collector.methods(t));
    }
    for f in &marked.functions {
        functions.extend(collector.free(f));
        functions.extend(collector.setter(f));
    }
    collector.end();
    types.extend(outcome::take::messages(&functions));
    let generic = collector.generic_definitions(&types);
    collector.stop_if_refused()?;
    types.extend(generic.into_iter().map(Shape::Definition));
    object::take::set_lent_symbols(&collector, &mut functions, &own_traits);
    let mut krate = Crate { own_traits, ..described(collector, types, functions) };
    operation::names::check_names(&mut krate);
    apart::settle::settle(&mut krate, &marked.types);
    exact::settle::settle(&mut krate, &marked.types);
    krate.helpers = closure::helpers::helpers(&format!("__blood_{}", krate.name), &mut krate.functions, &mut krate.own_traits);
    krate.find_recursive();
    Ok(krate)
}

/// Adds the types without a mark that the types marked as `data` reach, each with a path. Returns the generic ones.
fn add_reached_types(
    tcx: TyCtxt<'_>,
    marked: &mut Marked,
    paths: &mut HashMap<DefId, String>,
) -> data::Generics {
    let mut generic = data::Generics::new();
    for item in Collector::new(tcx, paths.clone(), marked, data::Generics::new()).reached_types() {
        if tcx.generics_of(item).is_empty() {
            let holder = marked.types.iter().find(|t: &&ExposedType| t.is_data).expect("one that reaches it");
            let reached = data::structs::without_mark(item, tcx.item_name(item), holder.span);
            paths.entry(item).or_insert_with(|| path_of(tcx, item));
            marked.types.push(reached);
        } else {
            generic.insert(item);
        }
    }
    generic
}

/// What the collector has found, without the compiler's types.
fn described(collector: Collector<'_, '_>, types: Vec<Shape>, functions: Vec<Function>) -> Crate {
    let tcx = collector.tcx;
    let is_unix = tcx.sess.target.families.iter().any(|f| f == "unix");
    let is_wasm = tcx.sess.target.is_like_wasm;
    let has_own_allocator = tcx.allocator_kind(()) == Some(AllocatorKind::Global);
    Crate {
        name: tcx.crate_name(LOCAL_CRATE).to_string(),
        target: tcx.sess.opts.target_triple.tuple().to_string(),
        uses_malloc: (is_unix || is_wasm) && !has_own_allocator,
        // WASI has a C library, and Rust uses its `malloc`.
        needs_allocator: is_wasm && tcx.sess.target.os == Os::Unknown && !has_own_allocator,
        shares_memory: is_wasm && has_own_allocator,
        throws: is_wasm && tcx.sess.panic_strategy() == PanicStrategy::Unwind,
        registered: crate::registered::symbols(tcx),
        types,
        functions,
        helpers: Vec::new(),
        data: collector.definitions(),
        foreign: collector.foreign(),
        skipped: collector.skipped,
        offered: collector.offered,
        serde: collector.serde,
        exact: collector.exact,
        apart: apart::count(tcx),
        enter: collector.runtime.enter,
        implements: false,
        own_traits: Vec::new(),
        implements_with_serde: false,
    }
}
