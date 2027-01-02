//! Whether something in the finished library asks which type a value of Blood has.
//!
//! All types of Blood are one to Rust: see [`crate::erased`]. A crate that keeps values by their `TypeId`, as
//! `http::Extensions` does, would give out a value of one type as one of another. Nothing in a signature says whether
//! a function does: `tokio::spawn` has the same bound `T: 'static`, and only passes the values on. But when the second
//! run is about to generate code, every function is known with its types, and this looks into those that have to do
//! with a value of Blood.
//!
//! A `Box<dyn Any>` asks nothing by itself, but its table of functions has `type_id`, so a crate that only keeps what it
//! will drop is refused as well. With the mark `#![blood::keeps_any]` such a library is built: [`resolve`] puts a function
//! that panics into the table, so nobody ever gets an identity that two types of Blood would share. Code that names the
//! type when it asks is refused as before.
//!
//! With the mark `#![blood::tells_types(16)]`, some types are told apart, and may be asked for: see [`crate::kinds::apart`].

use crate::erased;
use crate::import::{self, Culprit};
use crate::makers;
use crate::reasons;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::mir::mono::MonoItem;
use rustc_middle::mir::visit::Visitor;
use rustc_middle::mir::{Body, Const, ConstOperand, Location};
use rustc_middle::ty::{self, EarlyBinder, GenericArgsRef, Instance, PseudoCanonicalInput, TyCtxt, TypeVisitableExt, TypingEnv};
use rustc_span::{ErrorGuaranteed, Symbol, sym};
use std::collections::HashSet;
use std::sync::OnceLock;

/// The mark on the crate.
const KEEPS_ANY: &str = "keeps_any";

/// Whether the crate says that it never asks what a `dyn Any` is.
fn keeps_any(tcx: TyCtxt<'_>) -> bool {
    let mark = [Symbol::intern("blood"), Symbol::intern(KEEPS_ANY)];
    tcx.hir_attrs(rustc_hir::CRATE_HIR_ID).iter().any(|a| a.path_matches(&mark))
}

/// Whether this is `Any::type_id`, as the trait has it.
fn is_any_type_id(tcx: TyCtxt<'_>, item: DefId) -> bool {
    tcx.opt_item_name(item) == Some(sym::type_id)
        && tcx.trait_of_assoc(item).is_some_and(|of| tcx.is_diagnostic_item(sym::Any, of))
}

/// A name for how [`resolve`] answers: another one for each version of this file and of those that it asks.
pub fn answers() -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    [include_str!("told_apart.rs"), include_str!("erased.rs"), include_str!("erased/stand.rs")].hash(&mut hasher);
    format!("blood-{:016x}", hasher.finish())
}

type Key<'tcx> = PseudoCanonicalInput<'tcx, (DefId, GenericArgsRef<'tcx>)>;

/// rustc's query for the function behind a name, with another answer for `Any::type_id` of a type with a value of Blood in
/// it, in a crate with the mark.
pub fn resolve<'tcx>(tcx: TyCtxt<'tcx>, key: Key<'tcx>) -> Result<Option<Instance<'tcx>>, ErrorGuaranteed> {
    static INSTEAD: OnceLock<Option<DefId>> = OnceLock::new();
    let (item, args) = key.value;
    if is_any_type_id(tcx, item) && !args.has_param() && has_value(tcx, args) {
        let instead = INSTEAD.get_or_init(|| keeps_any(tcx).then(|| erased::unknown_type(tcx)));
        if let Some(instead) = instead {
            return Ok(Some(Instance::new_raw(*instead, args)));
        }
    }
    (rustc_interface::DEFAULT_QUERY_PROVIDERS.queries.resolve_instance_raw)(tcx, key)
}

/// Reports each function that asks.
pub fn check(tcx: TyCtxt<'_>) {
    for (instance, what) in all_that_ask(tcx) {
        tcx.dcx().span_err(tcx.def_span(instance.def_id()), what);
    }
}

/// The same for an import, with the wrappers that lead to each.
pub fn find<'tcx>(tcx: TyCtxt<'tcx>) -> Vec<Culprit> {
    let asking = all_that_ask(tcx);
    if asking.is_empty() {
        return Vec::new();
    }
    let calls = makers::calls(tcx);
    let culprit = |(instance, what): (Instance<'tcx>, String)| Culprit {
        wrappers: calls.wrappers_to(tcx, instance),
        types: import::types_in(tcx, instance.args),
        what,
        reason: reasons::ASKS_FOR_THE_TYPE,
    };
    asking.into_iter().map(culprit).collect()
}

/// Each function that asks, with what to say about it. Nothing else but the intrinsic `type_id` can tell.
fn all_that_ask(tcx: TyCtxt<'_>) -> Vec<(Instance<'_>, String)> {
    let mut found = Vec::new();
    let mut look = Look { tcx, seen: HashSet::new(), asks: false };
    for item in tcx.collect_and_partition_mono_items(()).codegen_units.iter().flat_map(|unit| unit.items()) {
        let MonoItem::Fn(instance) = *item.0 else { continue };
        // Only the crate itself can name such a type where its arguments have none, and what it calls can be inlined there.
        if !instance.def_id().is_local() && !has_value(tcx, instance.args) {
            continue;
        }
        look.asks = false;
        look.function(instance);
        if look.asks {
            let name = erased::readable(instance.to_string(), &[]);
            let message = format!(
                "`{name}` in this library asks for the `TypeId` of a value of Blood, and all types of Blood are one \
                 to Rust: it would take one for another. Remove what calls it, a function with a bound like \
                 `T: 'static` or a type that keeps values by their types, or give it a type of Rust. \
                 With `#![blood::tells_types(16)]` on the crate, Rust has a type for each of the first 16 that it gets, where \
                 a parameter is `'static` and not `Copy`"
            );
            found.push((instance, message));
        }
    }
    found
}

/// Whether there is a value in them of which Rust cannot know the type.
fn has_value<'tcx>(tcx: TyCtxt<'tcx>, args: GenericArgsRef<'tcx>) -> bool {
    let mut parts = args.iter().flat_map(|arg| arg.walk()).filter_map(|part| part.as_type());
    parts.any(|ty| (erased::parameter(tcx, ty).is_some() && !erased::is_told_apart(tcx, ty)) || erased::is_asked(tcx, ty))
}

struct Look<'tcx> {
    tcx: TyCtxt<'tcx>,
    seen: HashSet<Instance<'tcx>>,
    asks: bool,
}

impl<'tcx> Look<'tcx> {
    fn function(&mut self, instance: Instance<'tcx>) {
        if self.seen.insert(instance) {
            let body = self.tcx.instance_mir(instance.def);
            In { look: self, instance, is_constant: false }.visit_body(body);
        }
    }

    /// Code that runs in the compiler: a constant, or a function that one calls. It is in no list.
    fn constant(&mut self, instance: Instance<'tcx>) {
        let (tcx, item) = (self.tcx, instance.def_id());
        if !self.seen.insert(instance) {
            return;
        }
        if tcx.is_ctfe_mir_available(item) {
            In { look: self, instance, is_constant: true }.visit_body(tcx.mir_for_ctfe(item));
        } else if tcx.trivial_const(item).is_none() {
            // Nobody knows what is in it. A trivial one is a literal.
            self.asks = true;
        }
    }
}

struct In<'a, 'tcx> {
    look: &'a mut Look<'tcx>,
    instance: Instance<'tcx>,
    is_constant: bool,
}

impl<'tcx> Visitor<'tcx> for In<'_, 'tcx> {
    /// The code alone. A body also lists the constants of code that is gone from it, which are made and never used.
    fn visit_body(&mut self, body: &Body<'tcx>) {
        body.basic_blocks.iter_enumerated().for_each(|(block, data)| self.visit_basic_block_data(block, data));
    }

    fn visit_const_operand(&mut self, constant: &ConstOperand<'tcx>, _: Location) {
        let tcx = self.look.tcx;
        let env = TypingEnv::fully_monomorphized();
        let known = self.instance.instantiate_mir_and_normalize_erasing_regions(
            tcx,
            env,
            EarlyBinder::bind(constant.const_),
        );
        if let ty::FnDef(def, args) = *known.ty().kind()
            && has_value(tcx, args)
        {
            let is_intrinsic = tcx.intrinsic(def).is_some_and(|intrinsic| intrinsic.name == sym::type_id);
            // A call, which knows the type. The one in a table of functions is in no body.
            if is_intrinsic || is_any_type_id(tcx, def) {
                self.look.asks = true;
            } else if self.is_constant
                && let Ok(Some(called)) = Instance::try_resolve(tcx, env, def, args)
                && matches!(called.def, ty::InstanceKind::Item(_))
                && tcx.is_const_fn(called.def_id())
            {
                self.look.constant(called);
            }
        }
        let Const::Unevaluated(of, _) = known else { return };
        if !has_value(tcx, of.args) {
            return;
        }
        if let Some(part) = of.promoted {
            // Constants in the function that is being looked at, by a number.
            let body = &tcx.promoted_mir(of.def)[part];
            let of = Instance::new_raw(of.def, of.args);
            In { look: self.look, instance: of, is_constant: true }.visit_body(body);
        } else if let Ok(Some(found)) = Instance::try_resolve(tcx, env, of.def, of.args)
            && !matches!(tcx.def_kind(found.def_id()), DefKind::Fn | DefKind::AssocFn)
        {
            self.look.constant(found);
        } else {
            // Nobody knows what is in it.
            self.look.asks = true;
        }
    }
}
