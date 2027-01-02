//! Which kind a type is. Each arm asks the module of a kind, and the order of the arms is a part of the answer: a type is of
//! the first kind that takes it. That is asked in three ways: [`Collector::data`] for what crosses as words,
//! [`Collector::look`] for data of any size, and [`Collector::shape`] for anything that a signature may mention.

use super::{CHANGES_A_COPY, Collector, Refusal, Shape, UNSUPPORTED};
use crate::erased;
use crate::kinds::data::{NotData, Passed, take as data};
use crate::kinds::tuple::take::TUPLES;
use crate::kinds::rows::Collection;
use crate::kinds::{array, element, object, option, outcome, plain, range, rows, scalar, slice, text, tuple};
use crate::reasons;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, GenericArgsRef, Ty};
use rustc_span::sym;

impl<'tcx> Collector<'_, 'tcx> {
    /// A type that crosses as words, together with the texts and lists that it owns.
    pub fn plain(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let mut unexposed = Vec::new();
        self.data(ty, &mut unexposed).filter(|_| unexposed.is_empty())
    }

    /// Runs `look` on the parts of something that has a value of a type parameter in it, or if not `is_beside` on those of a type
    /// of the crate. Nothing with such a value crosses in a stream, so a list next to it has to be words, too.
    pub fn beside_values<T>(&self, is_beside: bool, look: impl FnOnce() -> T) -> T {
        let before = self.is_beside.replace(is_beside);
        let found = look();
        self.is_beside.set(before);
        found
    }

    /// What [`Self::plain`] would be if the types in `unexposed` were exposed, too. This is the same on every
    /// target, so it may not ask for a layout. It descends only into what a value holds in place, and into
    /// the elements of a list only if they have a value of Blood in them or next to them, so it ends for recursive types.
    pub fn data(&self, ty: Ty<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
        if let Some(name) = scalar::take::scalar(ty) {
            return Some(Shape::Scalar(name));
        }
        if let Some(number) = erased::parameter(self.tcx, ty) {
            return element::take::data(self, number);
        }
        if !self.is_beside.get() && rows::take::has_values(self, ty) {
            return self.beside_values(true, || self.data(ty, unexposed));
        }
        if let Some(name) = self.known(ty) {
            return Some(Shape::Scalar(name));
        }
        match *ty.kind() {
            ty::Char => Some(Shape::Scalar("char")),
            ty::Tuple(parts) if TUPLES.contains(&parts.len()) => tuple::take::data(self, parts, unexposed),
            ty::Array(of, len) => array::take::data(self, of, len, unexposed),
            ty::Tuple(parts) if parts.is_empty() => Some(scalar::take::unit()),
            ty::Adt(adt, _) if adt.is_phantom_data() => Some(scalar::take::phantom()),
            ty::Adt(adt, args) if self.is_option(adt) => option::take::data(self, args, unexposed),
            ty::Adt(adt, _) if self.is_string(adt) => Some(Shape::String),
            ty::Adt(adt, _) if self.is_ordering(adt) => Some(scalar::take::ordering()),
            ty::Adt(adt, args) if self.is_range(ty, adt) => range::take::data(self, adt, args, unexposed),
            ty::Adt(adt, args) if plain::take::bound_type(self.tcx) == Some(adt.did()) => {
                plain::take::bound(self, args, unexposed)
            }
            ty::Adt(adt, args) if self.is_vec(adt) => self.data_list(ty, args, unexposed),
            ty::Adt(adt, args) if self.tcx.is_diagnostic_item(sym::Cow, adt.did()) => text::take::cow(args),
            ty::Adt(adt, args) if adt.is_box() && self.exposed_with(ty).is_none() => plain::take::boxed(self, args, unexposed),
            ty::Adt(adt, args) if self.is_result(adt) && self.exposed_with(ty).is_none() => outcome::take::data(self, args, unexposed),
            ty::Adt(adt, args) => rows::take::collection(self, ty, unexposed)
                .or_else(|| plain::take::data(self, ty, adt, args, unexposed)),
            _ => None,
        }
    }

    /// The same for a `Vec`: of values of Blood, of numbers, or of what has such values in it.
    fn data_list(
        &self,
        ty: Ty<'tcx>,
        args: GenericArgsRef<'tcx>,
        unexposed: &mut Vec<DefId>,
    ) -> Option<Shape> {
        if !self.has_global_allocator(args.type_at(1)) {
            return None;
        }
        let of = args.type_at(0);
        // One that the crate exposes under a name is an object, and stays in Rust.
        let is_object = self.exposed_with(ty).is_some();
        match (erased::parameter(self.tcx, of), scalar::take::scalar(of)) {
            (Some(number), _) if !is_object => element::take::list(self, number),
            (_, Some(name)) => Some(Shape::Vec(name)),
            _ if is_object => None,
            _ => rows::take::data(self, Collection::Vec, of, unexposed),
        }
    }

    /// Any type a signature may mention somewhere. [`Self::parameter`], [`Self::result`] and
    /// [`Self::error_type`] decide what may stand where.
    pub fn shape(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        if let Some(plain) = self.plain(ty) {
            return Ok(plain);
        }
        if let Some(object) = self.object(ty) {
            return Ok(Shape::Object(object));
        }
        if let Some(value) = self.value_shape(ty) {
            return Ok(value);
        }
        if let Some(text) = self.lent_os_text(ty) {
            return Ok(text);
        }
        // Alone it is nothing, whatever it is of: see [`array::take::shape`].
        if let ty::Array(of, len) = *ty.kind()
            && self.array_len(len) == Some(0)
        {
            return array::take::shape(self, ty, of);
        }
        let not_data = match self.data_type(ty) {
            // In slots, if all else has words.
            Ok(data) if data.has_loose_object() => {
                let in_slots = match *ty.kind() {
                    ty::Adt(adt, args) if self.is_option(adt) => option::take::shape(self, args),
                    ty::Tuple(parts) if TUPLES.contains(&parts.len()) => tuple::take::shape(self, ty, parts),
                    _ => Err(Refusal::of(ty, UNSUPPORTED)),
                };
                let in_slots = in_slots.ok().filter(|shape| !shape.has_stream());
                return Ok(in_slots.unwrap_or_else(|| self.nested(ty, data, Passed::ByValue)));
            }
            Ok(data) => return Ok(self.nested(ty, data, Passed::ByValue)),
            Err(why) => why,
        };
        match *ty.kind() {
            ty::Ref(_, to, mutability) => self.lent(ty, to, mutability.is_mut()),
            ty::Adt(adt, args) if self.is_option(adt) => option::take::shape(self, args),
            ty::Tuple(parts) if TUPLES.contains(&parts.len()) => tuple::take::shape(self, ty, parts),
            ty::Array(of, _) if self.several(ty).is_some() => array::take::shape(self, ty, of),
            ty::Adt(adt, args)
                if args.types().next().is_some() && self.is_nameable(adt) && !self.is_result(adt) =>
            {
                Err(object::take::unnamed(self, ty, args, not_data))
            }
            // Only these can be exposed at all.
            ty::Adt(adt, args)
                if adt.did().is_local() || args.len() == args.regions().count() && !adt.is_union() =>
            {
                Err(object::take::unmarked(self, ty, adt))
            }
            ty::Alias(ty::Opaque, _) => Err(Refusal::of(
                ty,
                reasons::advised("has no name, and Blood needs one: return it alone, or in an `Option` or a `Result`"),
            )),
            // rustc wants the name of a type only for a message that it gets to see.
            _ => {
                let NotData { ty: part, why, .. } = not_data;
                let why = Refusal::of(part, why);
                Err(if part == ty { why } else { why.in_whole(ty) })
            }
        }
    }

    /// The type `ty`, which is a `&` or a `&mut` of `to`.
    fn lent(&self, ty: Ty<'tcx>, to: Ty<'tcx>, mutable: bool) -> Result<Shape, Refusal<'tcx>> {
        if let ty::Slice(element) = *to.kind()
            && let Some(list) = self.value_list(element)
        {
            return Ok(Shape::Ref { mutable, to: Box::new(list) });
        }
        match *to.kind() {
            ty::Str => Ok(text::take::shape(mutable)),
            ty::Slice(element) => slice::take::shape(self, element, mutable),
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
                // Rust changes a copy, and Blood gets that back. Objects would move to Rust and back.
                Shape::Nested(nested) if mutable && nested.data.moves() => Err(Refusal::of(ty, CHANGES_A_COPY)),
                to @ Shape::Nested(_) if mutable => Ok(Shape::Ref { mutable, to: Box::new(to) }),
                Shape::Nested(nested) => data::lent(ty, nested),
                Shape::Slice { mutable: true, .. }
                | Shape::Ref { .. }
                | Shape::Copied(_)
                | Shape::Message { .. }
                | Shape::Definition(_)
                | Shape::Closure(_) => Err(Refusal::of(ty, UNSUPPORTED)),
            },
        }
    }
}
