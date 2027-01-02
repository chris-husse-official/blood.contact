//! Whether something in the finished library keeps code that makes values of Blood.
//!
//! Where Rust makes a value of a type parameter by itself, by `T::default()` or with serde, there is none that could
//! say which type of Blood it is to have: all of them are one to Rust. The wrapper of the function that Blood has
//! called says it for as long as the call lasts. That is right as long as such code is reached by calls that rustc
//! knows, for each of these is about the same type parameter. It is wrong for code that is kept, by a call for one
//! type, and that runs in a call for another one: that would make a value of the wrong type.
//!
//! A type that is told apart is no such case, since its code is about one type of Blood: see [`crate::kinds::apart`].
//!
//! Code can only be kept, or handed to somebody who does not know what it is about, as a pointer to a function: in a
//! `dyn`, or by itself. A signature need not show it, for a `static` can have it. But when the second run is about to
//! generate code, every function is known with its types. So this follows all calls backwards from what makes such a
//! value, and refuses the library if any function that it meets is one that has its address taken.

use crate::erased;
use crate::kinds::apart;
use crate::import::{self, Culprit};
use crate::reader::is_of_std;
use crate::reasons;
use rustc_hir::def_id::DefId;
use rustc_middle::mir::interpret::{AllocId, GlobalAlloc, Scalar};
use rustc_middle::mir::mono::MonoItem;
use rustc_middle::mir::visit::Visitor;
use rustc_middle::mir::{
    Body, CastKind, ConstOperand, ConstValue, InlineAsmOperand, Local, Location, Operand, Place,
    ProjectionElem, Rvalue, SourceInfo, Statement, StatementKind, Terminator, TerminatorKind,
};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, EarlyBinder, Instance, Ty, TyCtxt, TypingEnv};
use rustc_span::{Span, sym};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

/// Reports each function whose address is taken and that can make a value of Blood.
pub fn check(tcx: TyCtxt<'_>) {
    let found = calls(tcx);
    let making = found.making();
    for wrapper in making.iter().filter(|of| is_wrapper(tcx, **of)) {
        tcx.dcx().err(no_type_said(tcx, *wrapper));
    }
    let mut said = HashSet::new();
    for kept in found.kept.iter().filter(|kept| making.contains(&kept.what)) {
        // Each is there once for every size of a value, and a `dyn` has more than one function.
        if said.insert((kept.item, kept.span)) {
            let is_here = !kept.span.is_dummy() && kept.item.is_local();
            let span = if is_here { kept.span } else { tcx.def_span(kept.item) };
            tcx.dcx().span_err(span, found.why_not_kept(tcx, kept));
        }
    }
}

/// The same for an import, with the wrappers that lead to each.
pub fn find(tcx: TyCtxt<'_>) -> Vec<Culprit> {
    let found = calls(tcx);
    let making = found.making();
    let reason = reasons::KEEPS_A_MAKER;
    let wrappers = making.iter().filter(|of| is_wrapper(tcx, **of)).map(|wrapper| Culprit {
        wrappers: found.wrappers_to(tcx, *wrapper),
        types: import::types_in(tcx, wrapper.args),
        what: no_type_said(tcx, *wrapper),
        reason,
    });
    let kept = found.kept.iter().filter(|kept| making.contains(&kept.what)).map(|kept| Culprit {
        wrappers: found.wrappers_to(tcx, kept.by),
        types: [kept.by.args, kept.what.args].iter().flat_map(|args| import::types_in(tcx, args)).collect(),
        what: found.why_not_kept(tcx, kept),
        reason,
    });
    wrappers.chain(kept).collect()
}

/// Looks at every function that can have to do with a value of Blood.
pub fn calls(tcx: TyCtxt<'_>) -> Found<'_> {
    let mut found =
        Found { callers: HashMap::new(), kept: Vec::new(), makers: Vec::new(), saying: HashSet::new() };
    for item in tcx.collect_and_partition_mono_items(()).codegen_units.iter().flat_map(|unit| unit.items()) {
        let MonoItem::Fn(instance) = *item.0 else { continue };
        if !is_about_values(tcx, instance) {
            continue;
        }
        if makes(tcx, instance) {
            found.makers.push(instance);
        }
        let body = tcx.instance_mir(instance.def);
        if says_which(tcx, body) {
            found.saying.insert(instance);
        }
        let direct = given_to_catch(tcx, body);
        In { tcx, instance, body, direct, found: &mut found }.visit_body(body);
    }
    found
}

/// Whether Blood can call it.
fn is_wrapper(tcx: TyCtxt<'_>, of: Instance<'_>) -> bool {
    erased::is_added(tcx, of.def_id()) && tcx.codegen_fn_attrs(of.def_id()).contains_extern_indicator()
}

/// The driver's own fault, and no crate's: it has not seen that the function may make one.
fn no_type_said(tcx: TyCtxt<'_>, wrapper: Instance<'_>) -> String {
    let name = tcx.def_path_str(wrapper.def_id());
    format!("`{name}` can make a value of a type parameter, and does not say of which type it is")
}

/// Whether the function can have to do with a value of Blood: one of its types says so, or it is the driver's own.
/// Those have such types inside, and name none.
fn is_about_values<'tcx>(tcx: TyCtxt<'tcx>, instance: Instance<'tcx>) -> bool {
    let mut parts = instance.args.iter().flat_map(|arg| arg.walk()).filter_map(|part| part.as_type());
    erased::is_added(tcx, instance.def_id())
        || parts.any(|ty| match ty.kind() {
            ty::Adt(adt, _) => erased::is_added(tcx, adt.did()),
            ty::Closure(item, _) | ty::Coroutine(item, _) | ty::FnDef(item, _) => {
                erased::is_added(tcx, *item)
            }
            _ => false,
        })
}

/// Whether the function says itself which type is made, so that it does not matter who calls it: a wrapper, or a future
/// that a runtime polls. What it calls for that may have been compiled into it.
fn says_which<'tcx>(tcx: TyCtxt<'tcx>, body: &Body<'tcx>) -> bool {
    let is_it = |item: DefId| {
        erased::is_added(tcx, item)
            && tcx.opt_item_name(item).is_some_and(|name| ["expect", "expect_none"].contains(&name.as_str()))
    };
    let inlined = body.source_scopes.iter().filter_map(|scope| scope.inlined);
    inlined.map(|(function, _)| function.def_id()).any(is_it)
        || body.basic_blocks.iter().any(|block| match &block.terminator().kind {
            TerminatorKind::Call { func, .. } => func.const_fn_def().is_some_and(|(item, _)| is_it(item)),
            _ => false,
        })
}

/// Whether this is what makes a value of Blood, whichever type is wanted: see `Making` in [`erased::SOURCE`], and
/// `EXPECTED` in `kinds/serde/bridge`.
fn makes<'tcx>(tcx: TyCtxt<'tcx>, instance: Instance<'tcx>) -> bool {
    let item = instance.def_id();
    // What is told apart is the same type of Blood for all: see `crate::kinds::apart`.
    let is_one = |of: DefId| {
        let ty = tcx.type_of(of).instantiate(tcx, instance.args);
        erased::is_value(tcx, ty) && erased::parameter(tcx, ty).is_none_or(|number| number < apart::FIRST)
    };
    // What a function of a trait of the crate asks that gets no value: see `kinds/own_trait/make.rs`.
    let is_wanted = erased::is_added(tcx, item)
        && tcx.opt_item_name(item).is_some_and(|name| name.as_str() == "wanted")
        && instance.args.const_at(1).try_to_target_usize(tcx).is_none_or(|number| (number as usize) < apart::FIRST);
    is_wanted
        || item.is_local()
            && tcx.opt_item_name(item).is_some_and(|name| ["default", "deserialize"].contains(&name.as_str()))
            && tcx.trait_impl_of_assoc(item).is_some_and(is_one)
}

/// Who calls whom, among the functions that can have to do with a value of Blood.
pub struct Found<'tcx> {
    /// Who calls a function, and in whose source that is.
    callers: HashMap<Instance<'tcx>, Vec<(Instance<'tcx>, DefId)>>,
    kept: Vec<Kept<'tcx>>,
    /// The functions that make a value, and those that say of which type it is to be.
    makers: Vec<Instance<'tcx>>,
    saying: HashSet<Instance<'tcx>>,
}

/// The function `by` takes the address of `what`.
struct Kept<'tcx> {
    by: Instance<'tcx>,
    what: Instance<'tcx>,
    /// Where that is written, which may be a function that has been compiled into `by`.
    item: DefId,
    span: Span,
}

impl<'tcx> Found<'tcx> {
    /// All functions that can make a value without saying which.
    fn making(&self) -> HashSet<Instance<'tcx>> {
        let mut next = self.makers.clone();
        let mut making: HashSet<_> = next.iter().copied().collect();
        while let Some(instance) = next.pop() {
            for (caller, _) in self.callers.get(&instance).into_iter().flatten() {
                if !self.saying.contains(caller) && making.insert(*caller) {
                    next.push(*caller);
                }
            }
        }
        making
    }

    /// The symbols of all wrappers from which `to` can be reached, also if only by its address.
    pub fn wrappers_to(&self, tcx: TyCtxt<'tcx>, to: Instance<'tcx>) -> BTreeSet<String> {
        let mut users: HashMap<Instance<'tcx>, Vec<Instance<'tcx>>> = HashMap::new();
        self.kept.iter().for_each(|kept| users.entry(kept.what).or_default().push(kept.by));
        let (mut seen, mut next, mut wrappers) = (HashSet::from([to]), vec![to], BTreeSet::new());
        while let Some(instance) = next.pop() {
            if is_wrapper(tcx, instance) {
                wrappers.insert(tcx.symbol_name(instance).name.to_string());
            }
            let callers = self.callers.get(&instance).into_iter().flatten().map(|(by, _)| by);
            let all = callers.chain(users.get(&instance).into_iter().flatten());
            next.extend(all.filter(|by| seen.insert(**by)));
        }
        wrappers
    }

    fn why_not_kept(&self, tcx: TyCtxt<'tcx>, kept: &Kept<'tcx>) -> String {
        let name = tcx.def_path_str(kept.item);
        let needed = self.first_caller(tcx, kept.by).filter(|exposed| *exposed != name);
        let needed = needed.map(|exposed| format!(", and `{exposed}` needs that")).unwrap_or_default();
        format!(
            "`{name}` takes the address of code that makes values of a type parameter, or asks its type something, for a `dyn` or a pointer to a \
             function{needed}. Whoever has that can call it at another time or on another thread, when nobody says which type \
             of Blood is wanted: all of them are one to Rust. Pass such code on by a type parameter of its own, `F: Fn(..)`, \
             make values of a type of Rust there, or mark the crate `#![blood::tells_types(16)]`, if the parameter is `'static`: then \
             each of so many types of Blood is one of its own"
        )
    }

    /// The nearest function that Blood can call and that leads to `from`, by its name.
    fn first_caller(&self, tcx: TyCtxt<'tcx>, from: Instance<'tcx>) -> Option<String> {
        let (mut seen, mut next) = (HashSet::from([from]), VecDeque::from([from]));
        while let Some(instance) = next.pop_front() {
            for (by, item) in self.callers.get(&instance).into_iter().flatten() {
                if erased::is_added(tcx, by.def_id()) {
                    // The wrapper calls it, or rustc has compiled it into the wrapper.
                    let exposed = [*item, instance.def_id()];
                    let exposed =
                        exposed.iter().find(|of| !erased::is_added(tcx, **of) && !is_of_std(tcx, **of));
                    if let Some(exposed) = exposed {
                        return Some(tcx.def_path_str(*exposed));
                    }
                }
                if seen.insert(*by) {
                    next.push_back(*by);
                }
            }
        }
        None
    }
}

/// The locals that `body` gives to the intrinsic `catch_unwind`. It takes pointers to two functions, and calls them.
fn given_to_catch<'tcx>(tcx: TyCtxt<'tcx>, body: &Body<'tcx>) -> HashSet<Local> {
    let blocks = body.basic_blocks.iter().filter(|block| {
        let TerminatorKind::Call { func, .. } = &block.terminator().kind else { return false };
        is_catch(tcx, func.ty(body, tcx))
    });
    let given = blocks.flat_map(|block| match &block.terminator().kind {
        TerminatorKind::Call { args, .. } => {
            args.iter().filter_map(|arg| arg.node.place()?.as_local()).collect()
        }
        _ => Vec::new(),
    });
    given.collect()
}

fn is_catch<'tcx>(tcx: TyCtxt<'tcx>, function: Ty<'tcx>) -> bool {
    let ty::FnDef(def, _) = function.kind() else { return false };
    tcx.intrinsic(*def).is_some_and(|intrinsic| intrinsic.name == sym::catch_unwind)
}

struct In<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &'a Body<'tcx>,
    /// What is put into these is called at once.
    direct: HashSet<Local>,
    found: &'a mut Found<'tcx>,
}

impl<'tcx> In<'_, 'tcx> {
    fn known(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        self.instance.instantiate_mir_and_normalize_erasing_regions(
            self.tcx,
            TypingEnv::fully_monomorphized(),
            EarlyBinder::bind(ty),
        )
    }

    fn calls(&mut self, callee: Instance<'tcx>, at: SourceInfo) {
        let item = self.written_in(at);
        self.found.callers.entry(callee).or_default().push((self.instance, item));
    }

    fn uses(&mut self, what: Instance<'tcx>, at: SourceInfo, is_direct: bool) {
        if is_direct {
            self.calls(what, at);
        } else {
            let item = self.written_in(at);
            self.found.kept.push(Kept { by: self.instance, what, item, span: at.span });
        }
    }

    /// The functions of which the constant has the address, or a part of it.
    fn in_constant(&mut self, constant: &ConstOperand<'tcx>, at: SourceInfo, is_direct: bool) {
        let env = TypingEnv::fully_monomorphized();
        let known = EarlyBinder::bind(constant.const_);
        let known = self.instance.instantiate_mir_and_normalize_erasing_regions(self.tcx, env, known);
        // One without a value is an error of the build.
        let Ok(value) = known.eval(self.tcx, env, constant.span) else { return };
        let start = match value {
            ConstValue::Scalar(Scalar::Ptr(pointer, _)) => pointer.provenance.alloc_id(),
            ConstValue::Indirect { alloc_id, .. } | ConstValue::Slice { alloc_id, .. } => alloc_id,
            _ => return,
        };
        for function in functions_in(self.tcx, start) {
            self.uses(function, SourceInfo { span: constant.span, ..at }, is_direct);
        }
    }

    /// Whether `local` is a borrow of something in the frame of this function, which nobody can have any more when it
    /// is gone.
    fn is_borrow_of_local(&self, local: Local) -> bool {
        let mut assigned =
            self.body.basic_blocks.iter().flat_map(|block| &block.statements).filter_map(|s| {
                let StatementKind::Assign(assign) = &s.kind else { return None };
                (assign.0.local == local).then_some(assign)
            });
        let (Some(only), None) = (assigned.next(), assigned.next()) else { return false };
        let is_result = self.body.basic_blocks.iter().any(|block| match &block.terminator().kind {
            TerminatorKind::Call { destination, .. } => destination.local == local,
            _ => false,
        });
        let (to, Rvalue::Ref(_, _, of)) = &**only else { return false };
        if is_result || to.as_local().is_none() || local.as_usize() <= self.body.arg_count {
            return false;
        }
        // A borrow of what another one is for is no longer than that.
        match of.projection.as_slice() {
            [ProjectionElem::Deref, ..] => of.local != local && self.is_borrow_of_local(of.local),
            all => all.iter().all(|part| *part != ProjectionElem::Deref),
        }
    }

    /// The function in whose source the code there is.
    fn written_in(&self, at: SourceInfo) -> DefId {
        let mut scope = Some(at.scope);
        while let Some(at) = scope {
            let data = &self.body.source_scopes[at];
            if let Some((inlined, _)) = data.inlined {
                return inlined.def_id();
            }
            scope = data.inlined_parent_scope;
        }
        self.instance.def_id()
    }

    fn cast(&mut self, to: &Place<'tcx>, value: &Rvalue<'tcx>, at: SourceInfo) {
        let Rvalue::Cast(CastKind::PointerCoercion(how, _), from, target) = value else { return };
        let (tcx, env) = (self.tcx, TypingEnv::fully_monomorphized());
        let source = self.known(from.ty(self.body, tcx));
        let is_direct = to.as_local().is_some_and(|to| self.direct.contains(&to));
        match (how, source.kind()) {
            (PointerCoercion::ReifyFnPointer(_), ty::FnDef(def, args)) => {
                if let Some(function) = Instance::resolve_for_fn_ptr(tcx, env, *def, args) {
                    self.uses(function, at, is_direct);
                }
            }
            (PointerCoercion::ClosureFnPointer(_), ty::Closure(def, args)) => {
                let function = Instance::resolve_closure(tcx, *def, args, ty::ClosureKind::FnOnce);
                self.uses(function, at, is_direct);
            }
            (PointerCoercion::Unsize, _) => {
                // The standard library calls a closure through a `&mut dyn FnMut` where it wants the code only once,
                // as `Once` does. It hands none of these on. Of any other crate nobody knows that: it could be for a
                // closure of Blood's, which calls a function for another type.
                let is_lent = from.place().and_then(|from| from.as_local()).is_some_and(|from| {
                    matches!(source.kind(), ty::Ref(..)) && self.is_borrow_of_local(from)
                });
                let is_direct = is_lent && is_of_std(tcx, self.written_in(at));
                let mut tables = Vec::new();
                unsized_to(source, self.known(*target), &mut tables);
                for (ty, of) in tables {
                    let of = of.principal().map(|of| tcx.instantiate_bound_regions_with_erased(of));
                    for function in functions_in(tcx, tcx.vtable_allocation((ty, of))) {
                        self.uses(function, at, is_direct);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The types in `source` that become a `dyn` in `target`, with that. All else in the two is the same.
fn unsized_to<'tcx>(
    source: Ty<'tcx>,
    target: Ty<'tcx>,
    found: &mut Vec<(Ty<'tcx>, &'tcx ty::List<ty::PolyExistentialPredicate<'tcx>>)>,
) {
    if source == target {
        return;
    }
    match (source.kind(), target.kind()) {
        (ty::Dynamic(..), _) => {}
        (_, ty::Dynamic(of, _)) => found.push((source, of)),
        (ty::Ref(_, a, _) | ty::RawPtr(a, _), ty::Ref(_, b, _) | ty::RawPtr(b, _)) => {
            unsized_to(*a, *b, found)
        }
        (ty::Pat(a, _), ty::Pat(b, _)) => unsized_to(*a, *b, found),
        (ty::Array(a, _) | ty::Slice(a), ty::Array(b, _) | ty::Slice(b)) => unsized_to(*a, *b, found),
        (ty::Tuple(a), ty::Tuple(b)) => a.iter().zip(b.iter()).for_each(|(a, b)| unsized_to(a, b, found)),
        (ty::Adt(_, a), ty::Adt(_, b)) => {
            a.types().zip(b.types()).for_each(|(a, b)| unsized_to(a, b, found));
        }
        _ => {}
    }
}

/// All functions of which the address is there, or somewhere that leads to.
fn functions_in(tcx: TyCtxt<'_>, start: AllocId) -> Vec<Instance<'_>> {
    let (mut seen, mut next, mut found) = (HashSet::from([start]), vec![start], Vec::new());
    while let Some(id) = next.pop() {
        let more = match tcx.global_alloc(id) {
            GlobalAlloc::Function { instance, .. } => {
                found.push(instance);
                continue;
            }
            // What is there forever is about no type of Blood.
            GlobalAlloc::Static(_) | GlobalAlloc::TypeId { .. } => continue,
            GlobalAlloc::Memory(memory) => {
                memory.inner().provenance().ptrs().values().map(|to| to.alloc_id()).collect()
            }
            GlobalAlloc::VTable(ty, of) => {
                let of = of.principal().map(|of| tcx.instantiate_bound_regions_with_erased(of));
                vec![tcx.vtable_allocation((ty, of))]
            }
        };
        next.extend(more.into_iter().filter(|id: &AllocId| seen.insert(*id)));
    }
    found
}

impl<'tcx> Visitor<'tcx> for In<'_, 'tcx> {
    fn visit_statement(&mut self, statement: &Statement<'tcx>, at: Location) {
        if let StatementKind::Assign(assign) = &statement.kind {
            self.cast(&assign.0, &assign.1, statement.source_info);
        }
        self.super_statement(statement, at);
    }

    fn visit_const_operand(&mut self, constant: &ConstOperand<'tcx>, at: Location) {
        self.in_constant(constant, *self.body.source_info(at), false);
    }

    fn visit_terminator(&mut self, terminator: &Terminator<'tcx>, at: Location) {
        let (tcx, here) = (self.tcx, terminator.source_info);
        match &terminator.kind {
            TerminatorKind::Call { func, args, .. } | TerminatorKind::TailCall { func, args, .. } => {
                let function = self.known(func.ty(self.body, tcx));
                if let ty::FnDef(def, of) = *function.kind()
                    && let Ok(Some(callee)) =
                        Instance::try_resolve(tcx, TypingEnv::fully_monomorphized(), def, of)
                {
                    self.calls(callee, here);
                }
                if is_catch(tcx, function) {
                    for arg in args {
                        if let Operand::Constant(constant) = &arg.node {
                            self.in_constant(constant, here, true);
                        }
                    }
                    return;
                }
            }
            TerminatorKind::Drop { place, .. } => {
                let ty = self.known(place.ty(self.body, tcx).ty);
                self.calls(Instance::resolve_drop_in_place(tcx, ty), here);
            }
            TerminatorKind::InlineAsm { operands, .. } => {
                for operand in operands {
                    let InlineAsmOperand::SymFn { value } = operand else { continue };
                    if let ty::FnDef(def, of) = *self.known(value.const_.ty()).kind()
                        && let Some(function) =
                            Instance::resolve_for_fn_ptr(tcx, TypingEnv::fully_monomorphized(), def, of)
                    {
                        self.uses(function, here, false);
                    }
                }
            }
            _ => {}
        }
        self.super_terminator(terminator, at);
    }
}
