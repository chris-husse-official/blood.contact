//! Closures that give a borrow, as `Fn(&Row) -> &str`. What such a closure gives may be a part of what it gets, and nothing
//! else: Rust may call it with something that lives as long as the program, and keep the answer for as long. So it must
//! not be a part of what the closure captures.
//!
//! Blood's checker can promise that of a function that captures nothing, a `fn(A) -> view R`. What Blood only has as a copy
//! is given away to it (`move`), as a part of that would be gone with the call. An answer that is `'static` can only be a
//! constant: Blood says `from {}` for that, and the closure may capture then.

use super::{Answer, Helped};
use crate::borrows;
use crate::subset::{Collector, Refusal, Shape};
use rustc_middle::ty::{self, ClosureKind, Region, Ty};

/// What an answer borrows.
#[derive(Clone, Copy, PartialEq)]
pub enum Lends {
    /// What the closure gets.
    Arguments,
    /// Nothing: it is there for as long as the program.
    Static,
}

const NAMED: &str = "is a borrow for a lifetime with a name, and what a closure of Blood's gives can only be a part of what it gets: \
                     leave the lifetime out";
const CHANGES: &str = "is a borrow that the closure gives of something that it may change: let it give a value of its own";
const SEVERAL: &str = "is a borrow that the closure gives of one of several things, and Blood cannot say of which: \
                       give all that it gets one lifetime, or let it give a value of its own";
const KEPT: &str = "is a borrow that the closure gives, and Rust may keep the closure: what its state lends could be gone before. \
                    Let it give a value of its own";
const OTHER: &str = "is a borrow that the closure gives, and Blood has only a copy of such a value: let it give a value of its own";

pub(super) const BY_TRAIT: &str = "is a borrow that the closure gives, and nothing says to the compiler of what it is one: \
                        let it give a value of its own";

impl<'tcx> Collector<'_, 'tcx> {
    /// What the answer `ty` of a closure borrows, if it does. `is_named`: for a lifetime that is none of the call.
    pub(super) fn closure_lends(
        &self,
        (kind, is_kept, is_named): (ClosureKind, bool, bool),
        gets: &[Ty<'tcx>],
        ty: Ty<'tcx>,
    ) -> Result<Option<Lends>, Refusal<'tcx>> {
        let refuse = |why: &'static str| Err(Refusal { ty, why: why.into() });
        let own = borrows::lifetimes(self.tcx, ty);
        let Some(first) = own.first().copied() else { return Ok(None) };
        if is_named || own.iter().any(|lifetime| *lifetime != first) {
            return refuse(NAMED);
        }
        // A `FnOnce` takes its state with it, and what it gives cannot be a part of that.
        if is_kept && (kind != ClosureKind::FnOnce || first.is_static()) {
            return refuse(KEPT);
        }
        if first.is_static() {
            return Ok(Some(Lends::Static));
        }
        let check = |of: &Ty<'tcx>| self.check_lends_to(*of, first).map_err(|why| Refusal { ty, why: why.into() });
        gets.iter().try_for_each(check)?;
        Ok(Some(Lends::Arguments))
    }

    /// Whether a part of `ty` may be given for `lifetime`.
    fn check_lends_to(&self, ty: Ty<'tcx>, lifetime: Region<'tcx>) -> Result<(), &'static str> {
        match *ty.kind() {
            ty::Ref(_, _, mutability) if mutability.is_mut() => Err(CHANGES),
            // What is behind the `&` lives for longer.
            ty::Ref(outer, ..) => (outer == lifetime).then_some(()).ok_or(SEVERAL),
            _ => {
                // An object that borrows belongs to the callback, which ends it before Rust has the answer.
                if self.object(ty).is_some_and(|object| object.lifetimes > 0 && object.drop_symbol.is_some()) {
                    return Err(OTHER);
                }
                let all = borrows::lifetimes(self.tcx, ty);
                all.iter().all(|own| *own == lifetime).then_some(()).ok_or(SEVERAL)
            }
        }
    }
}

/// Which borrows a closure can give: those of something that is where Rust has it, and objects that borrow.
pub(super) fn check_shape<'tcx>(ty: Ty<'tcx>, shape: &Shape) -> Result<(), Refusal<'tcx>> {
    let fits = match shape.optional().unwrap_or(shape) {
        Shape::Str => true,
        Shape::Slice { mutable, element, .. } => {
            !mutable && !element.holds_element() && !matches!(**element, Shape::Object(_))
        }
        Shape::Ref { mutable: false, to } => {
            matches!(&**to, Shape::Object(object) if object.drop_symbol.is_some())
        }
        Shape::Object(object) => object.drop_symbol.is_some(),
        _ => false,
    };
    if fits { Ok(()) } else { Err(Refusal { ty, why: OTHER.into() }) }
}

/// An answer that borrows. The wrappers have no name for its lifetime, so Rust gets it as one that lives for ever, and the
/// closure around it gives it for as long as its type says.
pub(super) fn answer(shape: Shape, source: String, lends: Lends) -> Answer {
    let put = Some(Helped { source, value: "rt::mem::transmute(value)", shape: None, symbol: String::new() });
    Answer { shape, put, in_room: false, lends: Some(lends) }
}

/// The error `ty`, which cannot borrow: what fails is not looked at by [`crate::borrows`], either.
pub(super) fn owned(ty: Ty<'_>, error: Answer) -> Result<Answer, Refusal<'_>> {
    if error.lends.is_some() { Err(Refusal { ty, why: OTHER.into() }) } else { Ok(error) }
}
