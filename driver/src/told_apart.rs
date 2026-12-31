//! Whether something in the finished library asks which type a value of Blood has.
//!
//! All types of Blood are one to Rust: see [`crate::erased`]. A crate that keeps values by their `TypeId`, as
//! `http::Extensions` does, would give out a value of one type as one of another. Nothing in a signature says whether
//! a function does: `tokio::spawn` has the same bound `T: 'static`, and only passes the values on. But when the second
//! run is about to generate code, every function is known with its types, and this looks into those that have to do
//! with a value of Blood.

use crate::erased;
use rustc_hir::def::DefKind;
use rustc_middle::mir::mono::MonoItem;
use rustc_middle::mir::visit::Visitor;
use rustc_middle::mir::{Const, ConstOperand, Location};
use rustc_middle::ty::{self, EarlyBinder, GenericArgsRef, Instance, TyCtxt, TypingEnv};
use rustc_span::sym;
use std::collections::HashSet;

/// Reports each function that asks. Nothing else but the intrinsic `type_id` can tell.
pub fn check(tcx: TyCtxt<'_>) {
    let mut look = Look { tcx, seen: HashSet::new(), asks: false };
    for item in tcx.collect_and_partition_mono_items(()).codegen_units.iter().flat_map(|unit| unit.items()) {
        let MonoItem::Fn(instance) = *item.0 else { continue };
        if !has_value(tcx, instance.args) {
            continue;
        }
        look.asks = false;
        look.function(instance);
        if look.asks {
            let name = erased::readable(instance.to_string(), &[]);
            let message = format!(
                "`{name}` in this library asks for the `TypeId` of a value of Blood, and all types of Blood are one \
                 to Rust: it would take one for another. Remove what calls it, a function with a bound like \
                 `T: 'static` or a type that keeps values by their types, or give it a type of Rust"
            );
            tcx.dcx().span_err(tcx.def_span(instance.def_id()), message);
        }
    }
}

fn has_value<'tcx>(tcx: TyCtxt<'tcx>, args: GenericArgsRef<'tcx>) -> bool {
    let mut parts = args.iter().flat_map(|arg| arg.walk()).filter_map(|part| part.as_type());
    parts.any(|ty| erased::parameter(tcx, ty).is_some())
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
            if tcx.intrinsic(def).is_some_and(|intrinsic| intrinsic.name == sym::type_id) {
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
