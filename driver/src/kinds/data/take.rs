//! Which types are data of any size.
//!
//! What counts as data never depends on the target. Which lists are copied as one block does, and the view says
//! which.

use super::maps::NO_HASHER;
use super::types::{Added, Data, Foreign, Nested, NotData, Passed};
use crate::marks::ExposedType;
use crate::subset::{Collector, Shape, UNSUPPORTED, is_loose, scalar};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty};
use rustc_span::{Symbol, sym};

const BORROWED: &str = "is a borrow, and data owns all its parts";

const SHARED: &str = "is shared by all who hold it, and Blood would get a copy";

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

    pub fn look(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Result<Data, NotData<'tcx>> {
        let tcx = self.tcx;
        let refuse = |why| Err(NotData { ty, why, path: Vec::new() });
        if let Some(name) = scalar(ty) {
            return Ok(Data::Scalar(name));
        }
        if let Some(why) = self.data.borrow().refused.get(&ty) {
            return Err(why.clone());
        }
        // A type that a program can write down has far fewer.
        if ty.walk().take(200).count() == 200 {
            return refuse(GROWS);
        }
        if let Some(part) = self.nameless(ty) {
            return Err(NotData { ty: part, why: NO_DEPENDENCY, path: Vec::new() });
        }
        let boxed = |data| Ok(Box::new(data));
        match *ty.kind() {
            ty::Char => Ok(Data::Scalar("char")),
            ty::Adt(adt, _) if self.is_duration(adt) => Ok(Data::Scalar("duration")),
            ty::Adt(adt, _) if self.tcx.is_lang_item(adt.did(), LangItem::OrderingEnum) => refuse(
                "crosses alone, in an `Option` or in a tuple: use an enum of the crate's own, or a number",
            ),
            ty::Tuple(parts) if parts.is_empty() => Ok(Data::Unit),
            // What `Eq` and the like have in Blood's standard library.
            ty::Tuple(parts) if parts.len() > 4 => refuse("has more than four parts, too many for Blood"),
            ty::Tuple(parts) if parts.len() == 1 => refuse("has one part, and Blood has no such tuple"),
            ty::Tuple(parts) => {
                Ok(Data::Tuple(parts.iter().map(|part| self.look(part, added)).collect::<Result<_, _>>()?))
            }
            ty::Array(of, len) => {
                let Some(len) = self.array_len(len) else { return refuse(UNSUPPORTED) };
                let of = self.look(of, added)?;
                if len == 0 {
                    return refuse("is empty, and Blood has no such array");
                }
                if len > 32 && !matches!(of, Data::Scalar(name) if !is_loose(name)) {
                    return refuse("is a long array of things that are no numbers: use a `Vec`");
                }
                Ok(Data::Array(boxed(of)?, len))
            }
            ty::Ref(..) => refuse(BORROWED),
            ty::Adt(adt, args) => {
                let is = |name: Symbol| tcx.is_diagnostic_item(name, adt.did());
                let of = |i: usize, added: &mut _| self.look(args.type_at(i), added).map(Box::new);
                if self.is_string(adt) {
                    return Ok(Data::String);
                }
                if self.is_option(adt) {
                    return Ok(Data::Option(of(0, added)?));
                }
                if is(sym::Result) {
                    return Ok(Data::Result(of(0, added)?, of(1, added)?));
                }
                if self.is_vec(adt) || is(sym::VecDeque) || adt.is_box() {
                    if !self.has_global_allocator(args.type_at(1)) {
                        return refuse("has an allocator of its own");
                    }
                    let to = args.type_at(0);
                    if let (true, ty::Slice(_) | ty::Str | ty::Dynamic(..)) = (adt.is_box(), to.kind()) {
                        return refuse(UNSUPPORTED);
                    }
                    let data = of(0, added)?;
                    if adt.is_box() {
                        return Ok(Data::Boxed(data));
                    }
                    let flat = self.is_vec(adt) && self.is_flat(to, &data);
                    return Ok(Data::List { of: data, flat });
                }
                if is(sym::HashMap) || is(sym::BTreeMap) {
                    if is(sym::HashMap) && !self.has_default(args.type_at(2)) {
                        return refuse(NO_HASHER);
                    }
                    let key = self.key(args.type_at(0), added)?;
                    return Ok(Data::Map { key, value: of(1, added)?, sorted: is(sym::BTreeMap) });
                }
                if is(sym::HashSet) || is(sym::BTreeSet) {
                    if is(sym::HashSet) && !self.has_default(args.type_at(1)) {
                        return refuse(NO_HASHER);
                    }
                    return Ok(Data::Set {
                        of: self.key(args.type_at(0), added)?,
                        sorted: is(sym::BTreeSet),
                    });
                }
                if is(sym::Cow) {
                    return if args.type_at(1).is_str() { Ok(Data::String) } else { refuse(UNSUPPORTED) };
                }
                if is(sym::Rc) || is(sym::Arc) {
                    return refuse(SHARED);
                }
                if let Some(stand_in) = self.stand_in(ty) {
                    let by = tcx.type_of(stand_in.by).instantiate_identity();
                    let data = self.look(by, added)?;
                    let Data::Named(_) = data else { return refuse(UNSUPPORTED) };
                    let is_made = self.is_made_from(ty, by);
                    let foreign = Foreign::StandIn { source: self.source(ty), by: self.source(by), is_made };
                    self.add_foreign(ty, foreign, added);
                    return Ok(data);
                }
                self.look_adt(ty, adt, args, added)
            }
            _ => refuse(UNSUPPORTED),
        }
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
