//! Parameters that take a closure: which ones Blood can fill, and what crosses when Rust calls it.
//!
//! These take one: `impl Fn(A) -> R`, `f: F` with such a bound for `F`, `&` or `&mut` of either, `&dyn Fn(A) -> R` and
//! `&mut dyn FnMut(A) -> R`. Blood lends those: see [`closure_lent`]. A bound or a pointer can ask for
//! one that Rust keeps: see [`closure_kept`](crate::kinds::closure_kept).

use super::bounds::{Bound, Bounds, parameter};
use super::make::fits;
use super::{Answer, Closure, Given, Helped, Kind};
use crate::borrows;
use crate::erased;
use crate::kinds::closure_lent;
use crate::reasons;
use crate::subset::{Collector, Refusal, STAYS, Shape, UNSUPPORTED};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, FnSig, Ty};

type Found<'tcx> = Result<Closure, Refusal<'tcx>>;

const NAMED: &str = "is a closure whose arguments have a lifetime with a name: leave the lifetime out";
const LENDS: &str =
    "is a borrow that the closure gives, and Blood cannot promise to keep it: let it give a value of its own";
const PART: &str = "has a value of Blood in it that stays in Rust: pass a `&mut` of that value itself";
const OPEN: &str = "is a type that the caller chooses, and Blood has to know those of a closure: write a function for one type";

impl<'tcx> Collector<'_, 'tcx> {
    /// The closure that a parameter of the type `ty` takes, if it takes one.
    pub fn closure(&self, closures: &Bounds<'tcx>, item: DefId, ty: Ty<'tcx>) -> Option<Found<'tcx>> {
        let tcx = self.tcx;
        let behind = closure_lent::take::behind_reference(ty).or_else(|| self.behind_pointer(ty));
        let (of, passed) = behind.unwrap_or((ty, ("", "")));
        if parameter(of).is_some() {
            return Some(self.called(closures.of(of)?, passed));
        }
        let refuse = |why: &'static str| Some(Err(Refusal { ty, why: why.into() }));
        match *of.kind() {
            ty::FnPtr(..) => refuse(reasons::advised(
                "is a function pointer, which has no room for what a closure of Blood's captures: \
                 take `impl Fn(..)` or `&dyn Fn(..)`",
            )),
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
                if is_named {
                    return refuse(reasons::advised(NAMED));
                }
                let result =
                    bounds.projection_bounds().next()?.map_bound(|b| b.term.as_type()).transpose()?;
                Some(self.called(self.bound(item, (kind, kept), parameters, result), passed))
            }
            _ => None,
        }
    }

    fn called(&self, bound: Bound<'tcx>, passed: (&'static str, &'static str)) -> Found<'tcx> {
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
        let parameters = parameters.iter().map(|ty| self.given(ty)).collect::<Result<_, _>>()?;
        let (ok, error) = match *bound.result.kind() {
            ty::Adt(adt, args) if self.is_result(adt) => (args.type_at(0), Some(args.type_at(1))),
            _ => (bound.result, None),
        };
        let answer = |ty: Ty<'tcx>| {
            if !borrows::lifetimes(self.tcx, ty).is_empty() {
                return Err(Refusal { ty, why: reasons::advised(LENDS).into() });
            }
            let shape = self.parameter(ty)?;
            let in_room = shape.holds_element();
            let put = (!in_room && !fits(&shape, error.is_some()))
                .then(|| Helped { source: self.source(ty), symbol: String::new() });
            Ok(Answer { shape, put, in_room })
        };
        let kind = match bound.kind {
            ClosureKind::Fn => Kind::Fn,
            ClosureKind::FnMut => Kind::FnMut,
            ClosureKind::FnOnce => Kind::FnOnce,
        };
        let whole =
            error.map(|error| format!("rt::result::Result<{}, {}>", self.source(ok), self.source(error)));
        let (result, error) = (answer(ok)?, error.map(answer).transpose()?);
        let (kept, is_copied) = (bound.kept, bound.is_copied);
        let mut closure = Closure { kind, kept, is_copied, passed, parameters, result, error };
        // An `Ok` or an `Err` that does not fit is written as a whole `Result`.
        if let Some(whole) = whole.filter(|_| !closure.is_parted()) {
            let answers = [&mut closure.result].into_iter().chain(&mut closure.error);
            answers.filter_map(|answer| answer.put.as_mut()).for_each(|put| put.source = whole.clone());
        }
        Ok(closure)
    }

    /// How an argument of a closure crosses: as a result does.
    fn given(&self, ty: Ty<'tcx>) -> Result<Given, Refusal<'tcx>> {
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && erased::parameter(self.tcx, to).is_some()
        {
            return Ok(Given { shape: self.shape(ty)?, changed: None, taken: None });
        }
        if let ty::Ref(_, to, mutability) = *ty.kind()
            && mutability.is_mut()
            && let Some(shape) = self.plain(to)
        {
            if shape.owns_buffer() {
                return Err(Refusal { ty, why: reasons::advised(STAYS).into() });
            }
            if shape.holds_element() {
                return Err(Refusal { ty, why: reasons::advised(PART).into() });
            }
            let changed = Some(Helped { source: self.source(to), symbol: String::new() });
            return Ok(Given { shape, changed, taken: None });
        }
        let shape = self.result(ty)?;
        if shape.has_places() {
            let why = reasons::advised("is a `&mut` slice, or has one in it, which Blood gets as a result only: pass the elements to the closure one by one");
            return Err(Refusal { ty, why: why.into() });
        }
        let value = shape.optional().unwrap_or(&shape);
        if shape.opaque().is_some() && !matches!(value, Shape::Object(_)) {
            let why = reasons::advised("holds an object next to other values: pass them to the closure one by one");
            return Err(Refusal { ty, why: why.into() });
        }
        Ok(Given { shape, changed: None, taken: None })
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
