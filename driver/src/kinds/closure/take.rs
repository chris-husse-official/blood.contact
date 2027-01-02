//! Parameters that take a closure: which ones Blood can fill, and what crosses when Rust calls it.
//!
//! These take one: `impl Fn(A) -> R`, `f: F` with such a bound for `F`, `&` or `&mut` of either, `&dyn Fn(A) -> R` and
//! `&mut dyn FnMut(A) -> R`. Blood lends those: see [`closure_lent`]. A bound or a pointer can ask for
//! one that Rust keeps: see [`closure_kept`](crate::kinds::closure_kept).

use super::bounds::{Bound, Bounds, parameter};
use super::make::fits;
use super::waits::Waits;
use super::{Answer, Closure, Given, Helped, Kind, lent};
use crate::borrows;
use crate::erased;
use crate::kinds::closure_kept::Kept;
use crate::kinds::closure_lent;
use crate::reasons;
use crate::subset::{Collector, Refusal, Shape, UNSUPPORTED};
use crate::wrappers::slots_in;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, FnSig, Ty};

type Found<'tcx> = Result<Closure, Refusal<'tcx>>;

const NAMED: &str = "is a closure whose arguments have a lifetime with a name: leave the lifetime out";
const PART: &str = "has a value of Blood in it that stays in Rust: pass a `&mut` of that value itself";
const OPEN: &str = "is a type that the caller chooses, and Blood has to know those of a closure: write a function for one type";

const POINTER: &str = "is a value of Blood that a function pointer gives, and a pointer has no room for what says of which type it is: \
                       take `impl Fn(..)`";

/// Around one that Rust has for ever.
const LEAKED: (&str, &str) = ("rt::boxed::Box::leak(rt::boxed::Box::new(", "))");

impl<'tcx> Collector<'_, 'tcx> {
    /// The closure that a parameter of the type `ty` takes, if it takes one.
    pub fn closure(&self, closures: &Bounds<'tcx>, item: DefId, ty: Ty<'tcx>) -> Option<Found<'tcx>> {
        let tcx = self.tcx;
        if let ty::Adt(adt, args) = *ty.kind()
            && self.is_option(adt)
        {
            let of = self.closure(closures, item, args.type_at(0))?;
            return Some(match of {
                Ok(closure) if closure.is_optional => return None,
                Ok(closure) => Ok(Closure { is_optional: true, ..closure }),
                // The type of the parameter says more.
                Err(why) if why.ty == args.type_at(0) => Err(Refusal { ty, ..why }),
                Err(why) => Err(why),
            });
        }
        let behind = closure_lent::take::behind_reference(ty).or_else(|| self.behind_pointer(ty));
        let (of, passed) = behind.unwrap_or((ty, ("", "")));
        let is_for_ever = matches!(ty.kind(), ty::Ref(lifetime, ..) if lifetime.is_static());
        let passed = if is_for_ever { LEAKED } else { passed };
        if parameter(of).is_some() {
            let bound = closures.of(of)?;
            let kept = if is_for_ever { Some(bound.kept.unwrap_or_default()) } else { bound.kept };
            return Some(self.called(Bound { kept, ..bound }, passed));
        }
        let refuse = |why: &'static str| Some(Err(Refusal { ty, why: why.into() }));
        match *of.kind() {
            ty::FnPtr(signature, header) => {
                let is_c = matches!(header.abi, rustc_abi::ExternAbi::C { .. });
                if !is_c && header.abi != rustc_abi::ExternAbi::Rust || header.c_variadic {
                    return refuse("is a function pointer with a calling convention that is neither Rust's nor C's");
                }
                let parameters = signature.map_bound(|signature| Ty::new_tup(tcx, signature.inputs()));
                let result = signature.map_bound(|signature| signature.output());
                let kept = Kept { send: true, sync: true, pointer: true, ..Kept::default() };
                let bound = self.bound(item, (ClosureKind::Fn, Some(kept)), parameters, result, false);
                Some(self.called(bound, passed).map(|closure| {
                    let annotated = closure.annotated.map(|of| super::Annotated { is_c, ..of });
                    Closure { annotated, ..closure }
                }))
            }
            ty::Dynamic(bounds, _) => {
                let principal = bounds.principal()?;
                let kind = tcx.fn_trait_kind_from_def_id(principal.def_id())?;
                if passed.0.is_empty() {
                    return refuse(UNSUPPORTED);
                }
                let kept = self.kept_by_type(ty, bounds.auto_traits());
                let parameters = principal.map_bound(|principal| principal.args.type_at(0));
                // Of a type, unlike of a bound, the body may assume that it is a valid one.
                let mut is_named = false;
                tcx.for_each_free_region(&parameters, |_| is_named = true);
                if is_named && !self.has_only_boxes_of_parameters(item) {
                    return refuse(reasons::advised(NAMED));
                }
                let result =
                    bounds.projection_bounds().next()?.map_bound(|b| b.term.as_type()).transpose()?;
                let bound = self.bound(item, (kind, kept), parameters, result, false);
                Some(self.called(bound, passed).map(|closure| {
                    let annotated = self.annotated_in_box(item, &closure, &bound);
                    Closure { annotated, ..closure }
                }))
            }
            _ => None,
        }
    }

    /// The same for a function of a trait that Blood implements, with its types, and the numbers of the parameters that the answer
    /// may be a part of. Unlike with a closure, Blood's checker can hold an `impl` to these.
    pub fn called_by_trait(&self, item: DefId, signature: ty::PolyFnSig<'tcx>) -> Result<(Closure, super::Annotated, Vec<usize>), Refusal<'tcx>> {
        let parameters = signature.map_bound(|signature| Ty::new_tup(self.tcx, signature.inputs()));
        let result = signature.map_bound(|signature| signature.output());
        let bound = self.bound(item, (ClosureKind::Fn, None), parameters, result, false);
        let ty::Tuple(types) = *bound.parameters.kind() else { unreachable!("they are one") };
        let annotated = self.annotated(types, bound.result, None);
        let given = borrows::lifetimes(self.tcx, bound.result);
        let lends = |ty: &Ty<'tcx>| borrows::lifetimes(self.tcx, *ty).iter().any(|own| given.contains(own));
        let lenders: Vec<usize> = (0..types.len()).filter(|i| lends(&types[*i])).collect();
        let gets: Vec<_> = lenders.iter().map(|i| types[*i]).collect();
        Ok((self.called_with(bound, ("", ""), &gets)?, annotated, lenders))
    }

    fn called(&self, bound: Bound<'tcx>, passed: (&'static str, &'static str)) -> Found<'tcx> {
        let ty::Tuple(parameters) = *bound.parameters.kind() else {
            return Err(Refusal { ty: bound.parameters, why: UNSUPPORTED.into() });
        };
        self.called_with(bound, passed, parameters)
    }

    /// `lenders`: what the answer may be a part of.
    fn called_with(&self, bound: Bound<'tcx>, passed: (&'static str, &'static str), lenders: &[Ty<'tcx>]) -> Found<'tcx> {
        let ty::Tuple(parameters) = *bound.parameters.kind() else {
            return Err(Refusal { ty: bound.parameters, why: UNSUPPORTED.into() });
        };
        for ty in parameters.iter().chain([bound.result]) {
            let is_open =
                |part: ty::GenericArg<'tcx>| part.as_type().is_some_and(|ty| self.value(ty).is_some());
            if ty.walk().any(is_open) {
                return Err(Refusal { ty, why: reasons::advised(OPEN).into() });
            }
        }
        let given = parameters.iter().map(|ty| self.given(ty)).collect::<Result<_, _>>()?;
        let annotated = (bound.is_by_trait || bound.waits == Some(Waits::Ready) || bound.same.is_some() || bound.kept.is_some_and(|kept| kept.pointer)).then(|| self.annotated(parameters, bound.result, bound.waits));
        let (ok, error) = match *bound.result.kind() {
            ty::Adt(adt, args) if self.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
            _ => (bound.result, None),
        };
        let answer = |ty: Ty<'tcx>| {
            if let Some(Shape::Cow(owned)) = self.plain(ty) {
                // Blood gives a text or a list of its own, which Rust has as `Cow::Owned`.
                let value = "rt::borrow::Cow::Owned(value)";
                let put = Helped { source: self.source(ty), value, shape: None, symbol: String::new() };
                return Ok(Answer { shape: *owned, put: Some(put), in_room: false, lends: None });
            }
            if let Some(owned) = self.owned_of_os_cow(ty) {
                let value = "rt::borrow::Cow::Owned(value)";
                let put = Helped { source: self.source(ty), value, shape: None, symbol: String::new() };
                return Ok(Answer { shape: self.parameter(owned)?, put: Some(put), in_room: false, lends: None });
            }
            let called = (bound.kind, bound.kept.is_some(), bound.is_named);
            if annotated.is_some() && bound.waits.is_none() && !borrows::lifetimes(self.tcx, ty).is_empty() {
                return Err(Refusal { ty, why: reasons::advised(lent::BY_TRAIT).into() });
            }
            if let Some(lends) = self.closure_lends(called, lenders, ty)? {
                let shape = self.parameter(ty)?;
                lent::check_shape(ty, &shape)?;
                return Ok(lent::answer(shape, self.source(ty), lends));
            }
            let shape = self.parameter(ty)?;
            let in_room = shape.holds_element();
            let put = (!in_room && !fits(&shape, error.is_some())).then(|| Helped {
                source: self.source(ty),
                value: "value",
                shape: None,
                symbol: String::new(),
            });
            Ok(Answer { shape, put, in_room, lends: None })
        };
        let kind = match bound.kind {
            ClosureKind::Fn => Kind::Fn,
            ClosureKind::FnMut => Kind::FnMut,
            ClosureKind::FnOnce => Kind::FnOnce,
        };
        let whole =
            error.map(|error| format!("rt::result::Result<{}, {}>", self.source(ok), self.source(error)));
        let result = answer(ok)?;
        let error = error.map(|ty| lent::owned(ty, answer(ty)?)).transpose()?;
        let (kept, copies) = (bound.kept, bound.copies);
        if kept.is_some_and(|kept| kept.pointer) && [Some(&result), error.as_ref()].into_iter().flatten().any(|answer| answer.in_room) {
            return Err(Refusal { ty: bound.result, why: POINTER.into() });
        }
        let mut closure = Closure { kind, kept, copies, passed, parameters: given, annotated, same: bound.same, waits: bound.waits, is_optional: false, result, error };
        // An `Ok` or an `Err` that does not fit is written as a whole `Result`.
        if let Some(whole) = whole.filter(|_| !closure.is_parted()) {
            let answers = [&mut closure.result].into_iter().chain(&mut closure.error);
            answers.filter_map(|answer| answer.put.as_mut()).for_each(|put| put.source = whole.clone());
        }
        Ok(closure)
    }

    /// Whether a closure can get one.
    pub fn can_be_given(&self, ty: Ty<'tcx>) -> bool {
        self.given(ty).is_ok()
    }

    /// How an argument of a closure crosses: as a result does.
    fn given(&self, ty: Ty<'tcx>) -> Result<Given, Refusal<'tcx>> {
        if let Some(given) = self.given_to_call(ty) {
            return given;
        }
        if let Some((new, put_into)) = self.as_given(ty) {
            return self.result(new).map(|shape| Given { shape, changed: None, taken: Vec::new(), put_into: Some(put_into) });
        }
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && erased::parameter(self.tcx, to).is_some()
        {
            return Ok(Given { shape: self.shape(ty)?, changed: None, taken: Vec::new(), put_into: None });
        }
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && let Some(shape) = self.plain(to)
        {
            if shape.holds_element() {
                return Err(Refusal { ty, why: reasons::advised(PART).into() });
            }
            if self.holds_unread(to) {
                return Err(Refusal::of(ty, reasons::packed()));
            }
            // What comes back may cross in another way.
            let back = if shape.owns_buffer() { Some(self.parameter(to)?) } else { None };
            let changed =
                Some(Helped { source: self.source(to), value: "value", shape: back, symbol: String::new() });
            return Ok(Given { shape, changed, taken: Vec::new(), put_into: None });
        }
        if let Some(given) = self.given_to_change(ty).or_else(|| self.data_to_change(ty)) {
            return given;
        }
        let shape = self.result(ty)?;
        // Blood cannot change what a borrowed `Option` or tuple holds.
        if shape.has_places() && !matches!(shape, Shape::Slice { .. }) {
            let why = reasons::advised("has a `&mut` slice in it, which a closure gets alone: pass the slice itself, an empty one for none");
            return Err(Refusal { ty, why: why.into() });
        }
        if !matches!(shape.optional().unwrap_or(&shape), Shape::Object(_)) {
            self.check_objects_in(ty, &shape)?;
        }
        Ok(Given { shape, changed: None, taken: Vec::new(), put_into: None })
    }

    /// Objects next to other values: all of it is the closure's, or nothing.
    fn check_objects_in(&self, ty: Ty<'tcx>, shape: &Shape) -> Result<(), Refusal<'tcx>> {
        let objects = slots_in(shape);
        let why = if objects.iter().any(|object| object.lifetimes > 0) {
            "holds an object that borrows next to other values: pass them to the closure one by one"
        } else if objects.iter().any(|object| object.drop_symbol.is_some()) && shape.borrows() {
            "holds an object next to a borrow: pass them to the closure one by one"
        } else {
            return Ok(());
        };
        Err(Refusal { ty, why: why.into() })
    }

    /// The signature with `()` for each closure, for the questions about what a result borrows. Refused if a lifetime
    /// links a closure to another parameter or to what the call `gives` in the end.
    pub fn without_closures(
        &self,
        signature: FnSig<'tcx>,
        gives: Ty<'tcx>,
        parameters: &[(String, Shape)],
    ) -> Result<FnSig<'tcx>, String> {
        let tcx = self.tcx;
        let is_closure = |i: usize| matches!(parameters[i].1, Shape::Closure(_));
        if !(0..parameters.len()).any(is_closure) {
            return Ok(signature);
        }
        let inputs = signature.inputs().iter().enumerate();
        let types = inputs.map(|(i, ty)| if is_closure(i) { tcx.types.unit } else { *ty });
        let types: Vec<_> = types.chain([signature.output()]).collect();
        // A future ends with the call, and only what it gives comes to Blood.
        let of_others: Vec<_> = types[..parameters.len()]
            .iter()
            .chain([&gives])
            .flat_map(|ty| borrows::lifetimes(tcx, *ty))
            .collect();
        closure_lent::take::check_lifetimes(tcx, signature.inputs(), parameters, &of_others)?;
        Ok(FnSig { inputs_and_output: tcx.mk_type_list(&types), ..signature })
    }
}
