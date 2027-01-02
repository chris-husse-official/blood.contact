//! Which types are data of any size. Such a value may be a parameter, also behind a `&` or as a slice, and a result, alone or
//! in an `Option`.
//!
//! What counts as data never depends on the target. Which lists are copied as one block does, and the view says
//! which.

use super::types::{Added, Data, Foreign, Held, Nested, NotData, Passed};
use crate::kinds::plain::take::HOLDS_MORE;
use crate::kinds::scalar::take::scalar;
use crate::kinds::{array, option, outcome, plain, range, text, tuple};
use crate::marks::ExposedType;
use crate::reasons;
use crate::subset::{Collector, Refusal, STAYS, Shape, UNSUPPORTED, is_loose};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty};
use rustc_span::{Symbol, sym};

/// Why there is no `&` of it. Of a list there is, by itself: see [`crate::kinds::slice`].
pub const MOVES: &str = "has objects in it, which would have to move to Rust: take it by value, or a slice of the objects";

const BORROWED: &str = "is a borrow, and data owns all its parts";

const SHARED: &str = "is shared by all who hold it, and what it holds is no value that Blood could get a copy of";

const NO_DEPENDENCY: &str = "is of a crate that this one does not depend on, so it has no name for it: add that crate, in the same \
     version, to the dependencies";

const GROWS: &str = "holds itself with ever larger type arguments";

impl<'tcx> Collector<'_, 'tcx> {
    /// The type as data, if it is.
    pub fn data_type(&self, ty: Ty<'tcx>) -> Result<Data, NotData<'tcx>> {
        let mut added = Added::default();
        let found = self.look(ty, &mut added);
        if found.is_err() {
            // These may rely on a type further up, which has turned out to be no data.
            let mut known = self.data.borrow_mut();
            for ty in &added.names {
                known.names.remove(ty);
            }
            known.definitions.retain(|(ty, _)| !added.names.contains(ty));
            for ty in &added.foreign {
                known.foreign.remove(ty);
            }
        }
        found
    }

    /// How a value of the type `ty`, which is `data`, crosses.
    pub fn nested(&self, ty: Ty<'tcx>, data: Data, passed: Passed) -> Shape {
        Shape::Nested(Nested { data, source: self.source(ty), passed, is_deep: false })
    }

    /// Whether the type crosses as words, so that the reason why it cannot cross in another way is worth reading.
    pub fn is_fixed_size(&self, ty: Ty<'tcx>) -> bool {
        self.plain(ty).is_some_and(|shape| !shape.owns_buffer())
    }

    /// The types without a mark that the types marked as `data` reach. Reports each marked type that is no data.
    pub fn reached_types(&self) -> Vec<DefId> {
        self.data.borrow_mut().reaching = true;
        for t in self.types.iter().filter(|t| t.is_data) {
            if self.tcx.generics_of(t.named()).requires_monomorphization(self.tcx) {
                continue; // Refused with better words later.
            }
            let ty = t.ty(self.tcx);
            if let Err(why) = self.data_type(ty) {
                self.report_not_data(t, &why);
            }
        }
        std::mem::take(&mut self.data.borrow_mut().reached)
    }

    pub fn report_not_data(&self, t: &ExposedType, why: &NotData<'tcx>) {
        let message = format!(
            "is marked as `data`, but it {}. Give Blood another type for it, with \
             `#[blood::expose(as = Type)] pub use`, or remove `data`, and Blood gets an object",
            self.blame(why)
        );
        self.error(t.span, t.name.as_str(), &message);
    }

    /// What is wrong with the type, after "it", with the way to the part that is to blame.
    pub fn blame(&self, NotData { ty, why, path }: &NotData<'tcx>) -> String {
        if path.is_empty() {
            return why.to_string();
        }
        let path: Vec<_> = path.iter().rev().map(|field| format!("`{field}`")).collect();
        format!("holds a `{ty}` (through {}), which {why}", path.join(", "))
    }

    /// The type as data, where `added` notes what this has found out. Each arm asks the module of a kind, and the order of the
    /// arms is a part of the answer, as in [`crate::subset::recognise`].
    pub fn look(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Result<Data, NotData<'tcx>> {
        let refuse = |why: &'static str| Err(NotData::of(ty, why));
        if let Some(name) = scalar(ty) {
            return Ok(Data::Scalar(name));
        }
        if let Some(name) = self.known(ty) {
            self.add_foreign(ty, Foreign::Known { source: self.source(ty), name }, added);
            return Ok(Data::Scalar(name));
        }
        if let Some(why) = self.data.borrow().refused.get(&ty) {
            return Err(why.clone());
        }
        // Before all else: a struct with public fields can be an object, too.
        if let Some(object) = self.look_object(ty, added) {
            return Ok(object);
        }
        // A type that a program can write down has far fewer.
        if ty.walk().take(200).count() == 200 {
            return refuse(GROWS);
        }
        if let Some(part) = self.nameless(ty) {
            return Err(match (reasons::is_import(), part.ty_adt_def()) {
                (true, Some(adt)) => NotData::of(part, self.how_to_expose(adt.did())),
                _ => NotData::of(part, NO_DEPENDENCY),
            });
        }
        match *ty.kind() {
            ty::Char => Ok(Data::Scalar("char")),
            ty::Adt(adt, _) if self.is_ordering(adt) => Ok(Data::Ordering),
            ty::Tuple(parts) => tuple::take::look(self, ty, parts, added),
            ty::Array(of, len) => array::take::look(self, ty, of, len, added),
            ty::Adt(adt, _) if adt.is_phantom_data() => Ok(Data::Unit),
            ty::Ref(..) => refuse(BORROWED),
            ty::Adt(adt, args) if plain::take::bound_type(self.tcx) == Some(adt.did()) => plain::take::look_bound(self, args, added),
            ty::Adt(adt, args) => {
                let is = |name: Symbol| self.tcx.is_diagnostic_item(name, adt.did());
                if self.is_range(ty, adt) {
                    range::take::look(self, args, added)
                } else if self.is_string(adt) {
                    Ok(Data::String)
                } else if let Some(text) = self.look_os_text(ty, added) {
                    Ok(text)
                } else if self.is_option(adt) {
                    option::take::look(self, args, added)
                } else if self.is_result(adt) {
                    outcome::take::look(self, args, added)
                } else if self.is_vec(adt) || is(sym::VecDeque) || adt.is_box() {
                    self.look_list(ty, adt, args, added)
                } else if is(sym::HashMap) || is(sym::BTreeMap) {
                    self.look_std_map(args, is(sym::BTreeMap), added)
                } else if is(sym::HashSet) || is(sym::BTreeSet) {
                    self.look_std_set(args, is(sym::BTreeSet), added)
                } else if is(sym::Cow) {
                    text::take::look_cow(ty, args)
                } else if self.is_shared(ty) {
                    self.look_shared(ty, args, added)
                } else if let Some(stand_in) = self.stand_in(ty) {
                    self.look_stand_in(ty, stand_in, added)
                } else {
                    self.look_adt(ty, adt, args, added)
                }
            }
            _ => refuse(UNSUPPORTED),
        }
    }

    /// Whether it is an `Rc` or an `Arc`.
    pub fn is_shared(&self, ty: Ty<'tcx>) -> bool {
        let is = |name| ty.ty_adt_def().is_some_and(|adt| self.tcx.is_diagnostic_item(name, adt.did()));
        is(sym::Rc) || is(sym::Arc)
    }

    /// An `Rc` or an `Arc` of data, which crosses as what it holds. Nothing in data can change behind a `&`, so nobody can tell
    /// a copy of it, other than by its address and by the count. An object is not copied.
    fn look_shared(&self, ty: Ty<'tcx>, args: GenericArgsRef<'tcx>, added: &mut Added<'tcx>) -> Result<Data, NotData<'tcx>> {
        if !self.has_global_allocator(args.type_at(1)) {
            return Err(NotData::of(ty, "has an allocator of its own"));
        }
        let to = args.type_at(0);
        let (held, of) = match *to.kind() {
            ty::Dynamic(..) => return Err(NotData::of(ty, UNSUPPORTED)),
            ty::Str => (Held::Text, Ok(Data::String)),
            ty::Slice(part) => (Held::List, self.look(part, added).map(|of| self.list(part, of))),
            _ => (Held::Value, self.look(to, added)),
        };
        // Why `to` is no data says less than that it is shared.
        match of {
            Ok(of) if !of.has_object() => {
                self.add_foreign(ty, Foreign::Shared { source: self.source(ty), held }, added);
                Ok(of)
            }
            _ => Err(NotData::of(ty, SHARED)),
        }
    }

    /// A `Vec`, a `VecDeque` or a `Box`.
    fn look_list(
        &self,
        ty: Ty<'tcx>,
        adt: AdtDef<'tcx>,
        args: GenericArgsRef<'tcx>,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        if !self.has_global_allocator(args.type_at(1)) {
            return Err(NotData::of(ty, "has an allocator of its own"));
        }
        let to = args.type_at(0);
        // A box of a list is a list, and one of a text a text: it only has no room for more.
        match *to.kind() {
            ty::Str => return Ok(Data::String),
            ty::Slice(part) => return Ok(self.list(part, self.look(part, added)?)),
            ty::Dynamic(..) => return Err(NotData::of(ty, UNSUPPORTED)),
            _ => {}
        }
        let of = Box::new(self.look(to, added)?);
        if adt.is_box() {
            // Blood has each object in a box already, and the stream has nothing of either.
            if let Data::Object { .. } = *of {
                return Ok(*of);
            }
            return Ok(Data::Boxed(of));
        }
        let flat = self.is_vec(adt) && self.is_flat(to, &of);
        Ok(Data::List { of, flat })
    }

    /// The list with the elements `ty`, which are `data`.
    fn list(&self, ty: Ty<'tcx>, data: Data) -> Data {
        Data::List { flat: self.is_flat(ty, &data), of: Box::new(data) }
    }

    /// Whether a list of these crosses as one block, in both directions. The two languages then have the same bytes for
    /// each.
    pub fn is_flat(&self, ty: Ty<'tcx>, data: &Data) -> bool {
        match data {
            Data::Scalar(name) => !is_loose(name) && self.c_layout(ty).is_some(),
            // One that crosses as another type is written as that.
            Data::Named(_) => {
                ty.ty_adt_def().is_some_and(|adt| adt.is_struct())
                    && self.stand_in(ty).is_none()
                    && self.c_layout(ty).is_some_and(|(size, _)| size > 0)
            }
            _ => false,
        }
    }
}

/// `&` of such a value.
pub fn lent(ty: Ty<'_>, nested: Nested) -> Result<Shape, Refusal<'_>> {
    if nested.data.moves() {
        return Err(Refusal::of(ty, MOVES));
    }
    match nested.passed {
        Passed::ByValue => Ok(Shape::Nested(Nested { passed: Passed::ByRef, ..nested })),
        Passed::ByRef
        | Passed::AsSlice
        | Passed::AsDeref
        | Passed::AsOptionalDeref
        | Passed::AsOptionalRef
        | Passed::AsLent(_) => Err(Refusal::of(ty, UNSUPPORTED)),
    }
}

/// The parameter `ty`, which takes a `value` with a text or a list in it, as a stream.
pub fn parameter<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    value: Ty<'tcx>,
    passed: Passed,
) -> Result<Shape, Refusal<'tcx>> {
    match c.data_type(value) {
        Ok(data) if passed != Passed::ByValue && data.moves() => Err(Refusal::of(ty, MOVES)),
        Ok(data) => Ok(c.nested(value, data, passed)),
        Err(_) => Err(Refusal::of(ty, HOLDS_MORE)),
    }
}

pub fn result<'tcx>(ty: Ty<'tcx>, nested: &Nested, shape: &Shape) -> Result<Shape, Refusal<'tcx>> {
    match nested.passed {
        Passed::ByValue => Ok(shape.clone()),
        // A copy of it says as much as the one that stays in Rust: nothing in data can change behind a `&`.
        Passed::ByRef | Passed::AsSlice if !nested.data.moves() => Ok(shape.clone()),
        Passed::AsDeref | Passed::AsOptionalDeref | Passed::AsOptionalRef => Ok(shape.clone()),
        Passed::ByRef | Passed::AsSlice | Passed::AsLent(_) => Err(Refusal::of(ty, reasons::advised(STAYS))),
    }
}
