//! Data of any size: values whose parts are all public, with lists, boxes and maps among them. Such a type may hold
//! itself. It crosses by value, in both directions, as a stream (see [`crate::parcel`]).
//!
//! What counts as data never depends on the target. Which lists are copied as one block does, and the view says
//! which.

use super::{Collector, Object, Plain, PlainKind, Shape, UNSUPPORTED, is_loose, scalar};
use crate::erased;
use crate::generic;
use crate::marks::{ExposedType, Methods, StandIn};
use rustc_hir::LangItem;
use rustc_hir::def_id::DefId;
use rustc_infer::infer::TyCtxtInferExt;
use rustc_middle::ty::print::with_no_trimmed_paths;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty, TyCtxt, TypingEnv};
use rustc_span::{DUMMY_SP, Symbol, sym};
use rustc_trait_selection::infer::InferCtxtExt;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// A type that is data, where it is used.
#[derive(Clone, PartialEq)]
pub enum Data {
    Unit,
    /// By its Rust name; `char` is one, too.
    Scalar(&'static str),
    String,
    /// `flat` if the elements cross as one block, as Rust has them in memory.
    List {
        of: Box<Data>,
        flat: bool,
    },
    Boxed(Box<Data>),
    Option(Box<Data>),
    Result(Box<Data>, Box<Data>),
    Tuple(Vec<Data>),
    Array(Box<Data>, u64),
    /// `sorted` if it is a `BTreeMap`. Blood gets the entries in the order in which Rust goes through them.
    Map {
        key: Box<Data>,
        value: Box<Data>,
        sorted: bool,
    },
    Set {
        of: Box<Data>,
        sorted: bool,
    },
    /// One of the [`Definition`]s.
    Named(String),
}

impl Data {
    /// Whether it is a text and nothing else, in a box perhaps.
    pub fn is_text(&self) -> bool {
        match self {
            Data::String => true,
            Data::Boxed(of) => of.is_text(),
            _ => false,
        }
    }
}

/// A value that crosses as a stream, or the parameter that takes one.
#[derive(Clone)]
pub struct Nested {
    pub data: Data,
    /// The type of the value as Rust source.
    pub source: String,
    pub passed: Passed,
    /// Whether a type in it can hold itself, so that a value has no fixed depth.
    pub is_deep: bool,
}

/// How a function takes the value that the wrapper has made.
#[derive(Clone, Copy, PartialEq)]
pub enum Passed {
    ByValue,
    ByRef,
    AsSlice,
    /// As the `&[&str]` that borrows each text of a list.
    AsTexts,
}

#[derive(Clone)]
pub struct Definition {
    pub name: String,
    /// The type as Rust source, with its arguments.
    pub source: String,
    pub is_enum: bool,
    /// One, except for an enum.
    pub variants: Vec<Variant>,
    /// Whether the crate may add variants. The wrappers belong to one version of it, so there are none to come, but
    /// rustc wants to hear about them.
    pub is_open: bool,
    /// Whether lists of it are copied as one block.
    pub is_flat: bool,
    /// Whether it can hold itself.
    pub is_recursive: bool,
    /// Whether it is, or is part of, a key of a map or an element of a set.
    pub is_key: bool,
}

#[derive(Clone)]
pub struct Variant {
    pub name: String,
    /// The name as Rust source; empty for a struct.
    pub ident: String,
    /// Each with its name, the name as Rust source and its type.
    pub fields: Vec<(String, String, Data)>,
}

/// A type that is no list or map of the standard library, and that the wrappers need an implementation for.
#[derive(Clone)]
pub enum Foreign {
    /// A map of another crate, with its key and value, all as Rust source.
    Map { source: String, key: String, value: String },
    /// `source` crosses as `by`. Without `is_made`, Rust cannot make one from that, and nothing takes one.
    StandIn { source: String, by: String, is_made: bool },
}

/// Why a type is no data.
#[derive(Clone)]
pub struct NotData<'tcx> {
    /// The part that is to blame, and what is wrong with it.
    pub ty: Ty<'tcx>,
    pub why: &'static str,
    /// The fields on the way to it, the last one first.
    pub path: Vec<String>,
}

/// What is known so far.
#[derive(Default)]
pub struct DataTypes<'tcx> {
    /// The structs and enums that are data, by the name in Blood.
    names: HashMap<Ty<'tcx>, String>,
    pub definitions: Vec<(Ty<'tcx>, Definition)>,
    refused: HashMap<Ty<'tcx>, NotData<'tcx>>,
    foreign: HashMap<Ty<'tcx>, Foreign>,
    /// Types without a mark that a type marked as `data` reaches, in the order in which they were found.
    reached: Vec<DefId>,
    /// Whether to add to `reached`.
    reaching: bool,
}

impl DataTypes<'_> {
    /// Whether Blood can look the value up. `named` gets the types that it is made of.
    fn can_be_key(&self, key: &Data, named: &mut HashSet<String>) -> bool {
        match key {
            Data::Scalar(name) => !name.starts_with('f'),
            Data::Unit | Data::String => true,
            Data::Tuple(parts) => parts.iter().all(|part| self.can_be_key(part, named)),
            Data::Option(of) | Data::Boxed(of) | Data::List { of, .. } => self.can_be_key(of, named),
            Data::Result(ok, error) => self.can_be_key(ok, named) && self.can_be_key(error, named),
            Data::Named(name) => {
                if !named.insert(name.clone()) {
                    return true;
                }
                // It is not there while its own fields are looked at: a type that is a key inside itself.
                let known = self.definitions.iter().find(|(_, d)| d.name == *name);
                known.is_some_and(|(_, d)| {
                    let mut fields = d.variants.iter().flat_map(|v| &v.fields);
                    fields.all(|(_, _, data)| self.can_be_key(data, named))
                })
            }
            _ => false,
        }
    }
}

/// What one question has added to [`DataTypes`]; if the answer is no, it goes away again.
#[derive(Default)]
struct Added<'tcx> {
    names: Vec<Ty<'tcx>>,
    foreign: Vec<Ty<'tcx>>,
}

const BORROWED: &str = "is a borrow, and data owns all its parts";
const SHARED: &str = "is shared by all who hold it, and Blood would get a copy";
const HIDES: &str = "has a private field, so Blood cannot see into it";
pub const PACKED: &str = "is packed, so its fields cannot be borrowed: remove `packed`, or keep it private and expose \
     functions that copy the fields";
pub const NO_HASHER: &str = "has a hasher with no `Default`, so Rust cannot make one from what Blood sends: take a `Vec` of \
     pairs, or derive `Default` for the hasher";
const NO_DEPENDENCY: &str = "is of a crate that this one does not depend on, so it has no name for it: add that crate, in the same \
     version, to the dependencies";
const GROWS: &str = "holds itself with ever larger type arguments";
const NO_KEY: &str = "cannot be a key in Blood: a key is a number, a `char`, a text, or made of these";

impl<'tcx> Collector<'_, 'tcx> {
    /// The types without a mark that the types marked as `data` reach. Reports each marked type that is no data.
    pub(super) fn reached_types(&self) -> Vec<DefId> {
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

    pub(super) fn report_not_data(&self, t: &ExposedType, why: &NotData<'tcx>) {
        let message = format!(
            "is marked as `data`, but it {}. Give Blood another type for it, with \
             `#[blood::expose(as = Type)] pub use`, or remove `data`, and Blood gets an object",
            self.blame(why)
        );
        self.error(t.span, t.name.as_str(), &message);
    }

    /// What is wrong with the type, after "it", with the way to the part that is to blame.
    pub(super) fn blame(&self, NotData { ty, why, path }: &NotData<'tcx>) -> String {
        if path.is_empty() {
            return why.to_string();
        }
        let path: Vec<_> = path.iter().rev().map(|field| format!("`{field}`")).collect();
        format!("holds a `{ty}` (through {}), which {why}", path.join(", "))
    }

    /// The type as data, if it is.
    pub(super) fn data_type(&self, ty: Ty<'tcx>) -> Result<Data, NotData<'tcx>> {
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
    pub(super) fn nested(&self, ty: Ty<'tcx>, data: Data, passed: Passed) -> Shape {
        Shape::Nested(Nested { data, source: self.source(ty), passed, is_deep: false })
    }

    /// Whether the type crosses as words, so that the reason why it cannot cross in another way is worth reading.
    pub(super) fn is_fixed_size(&self, ty: Ty<'tcx>) -> bool {
        self.plain(ty).is_some_and(|shape| !shape.owns_buffer())
    }

    /// What the struct or enum `ty` consists of, which [`Self::data_type`] has accepted.
    pub(super) fn definition(&self, ty: Ty<'tcx>) -> Definition {
        let known = self.data.borrow();
        known.definitions.iter().find(|(other, _)| *other == ty).expect("known").1.clone()
    }

    pub(super) fn definitions(&self) -> Vec<Definition> {
        self.data.borrow().definitions.iter().map(|(_, definition)| definition.clone()).collect()
    }

    /// The types that a generic type has become. Each has a name made from the arguments.
    pub(super) fn generic_definitions(&self, types: &[Shape]) -> Vec<Definition> {
        let known = self.data.borrow();
        let generic = known.definitions.iter().filter(|(ty, _)| self.exposed_as(*ty).is_none());
        let mut found: Vec<Definition> = Vec::new();
        for (ty, definition) in generic {
            let is_taken = |other: &Shape| match other {
                Shape::Object(Object { name, .. })
                | Shape::Message { name, .. }
                | Shape::Definition(Definition { name, .. })
                | Shape::Plain(Plain { kind: PlainKind::Struct(name) | PlainKind::Enum(name), .. }) => {
                    *name == definition.name
                }
                _ => false,
            };
            if types.iter().any(is_taken) || found.iter().any(|other| other.name == definition.name) {
                let message = format!(
                    "needs the name `{}` in Blood, which another type has: give it one of its own, as in \
                     `#[blood::expose] pub type Other = {ty};`",
                    definition.name
                );
                self.error(DUMMY_SP, &ty.to_string(), &message);
            }
            found.push(definition.clone());
        }
        found
    }

    /// The mark that says that the type crosses as another one.
    pub(super) fn stand_in(&self, ty: Ty<'tcx>) -> Option<&StandIn> {
        let ty = self.erased(ty);
        self.stand_ins.iter().find(|s| s.theirs(self.tcx) == ty)
    }

    /// Whether there is an `impl From<by> for ty`.
    fn is_made_from(&self, ty: Ty<'tcx>, by: Ty<'tcx>) -> bool {
        let from = self.tcx.get_diagnostic_item(sym::From).expect("a trait of the standard library");
        let (infcx, env) =
            self.tcx.infer_ctxt().build_with_typing_env(TypingEnv::fully_monomorphized());
        infcx.type_implements_trait(from, [ty, by], env).must_apply_modulo_regions()
    }

    /// A type in `ty` that crosses as another one and that Rust cannot make from that: a result can have it, and
    /// nothing that Blood gives.
    pub(super) fn only_given(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let tcx = self.tcx;
        let is_one_way =
            |s: &&StandIn| !self.is_made_from(s.theirs(tcx), tcx.type_of(s.by).instantiate_identity());
        let all: Vec<Ty<'tcx>> = self.stand_ins.iter().filter(is_one_way).map(|s| s.theirs(tcx)).collect();
        if all.is_empty() {
            return None;
        }
        let (mut seen, mut open) = (HashSet::new(), vec![ty]);
        while let Some(ty) = open.pop() {
            let mut parts = ty.walk();
            while let Some(part) = parts.next() {
                let Some(part) = part.as_type().filter(|part| seen.insert(*part)) else { continue };
                let ty::Adt(adt, args) = *part.kind() else { continue };
                if all.contains(&self.erased(part)) {
                    return Some(part);
                }
                // An object stays in Rust with all it has. What is no data has no part that crosses.
                if self.objects.contains_key(&self.erased(part)) {
                    parts.skip_current_subtree();
                } else if self.data.borrow().names.contains_key(&part)
                    && self.stand_in(part).is_none()
                {
                    open.extend(adt.all_fields().map(|field| field.ty(self.tcx, args)));
                }
            }
        }
        None
    }

    /// Reports the types for which `as` names a type that they cannot be converted into.
    pub(super) fn check_stand_ins(&self) {
        if self.stand_ins.is_empty() {
            return;
        }
        let tcx = self.tcx;
        let from = tcx.get_diagnostic_item(sym::From).expect("a trait of the standard library");
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::fully_monomorphized());
        let implements =
            |to, of| infcx.type_implements_trait(from, [to, of], env).must_apply_modulo_regions();
        for StandIn { item, by, span } in self.stand_ins {
            let (name, other) = (tcx.item_name(*item), tcx.item_name(*by));
            if !tcx.generics_of(*item).is_empty() || !tcx.generics_of(*by).is_empty() {
                self.error(*span, name.as_str(), "cannot cross as another type: one of the two is generic");
                continue;
            }
            let (ty, by) = (tcx.type_of(*item), tcx.type_of(*by));
            let (ty, by) = (ty.instantiate_identity(), by.instantiate_identity());
            let by_ref = Ty::new_imm_ref(tcx, tcx.lifetimes.re_erased, ty);
            if !implements(by, by_ref) {
                let message = format!(
                    "cannot cross as `{other}`: that needs `impl From<&{name}> for {other}`, and \
                     `impl From<{other}> for {name}` if Blood gives one to Rust"
                );
                self.error(*span, name.as_str(), &message);
            } else if self.plain(by).is_none()
                && let Err(NotData { ty: part, why, .. }) = self.data_type(by)
            {
                let message = format!("cannot cross as `{other}`, which is no data: `{part}` {why}");
                self.error(*span, name.as_str(), &message);
            }
        }
    }

    /// The implementations that the wrappers need for types of other crates.
    pub(super) fn foreign(&self) -> Vec<Foreign> {
        let mut all: Vec<_> = self.data.borrow().foreign.values().cloned().collect();
        all.sort_by(|a, b| a.source().cmp(b.source()));
        all
    }

    fn look(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Result<Data, NotData<'tcx>> {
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

    /// The type, or the first of its arguments, that the wrappers cannot name: one of a crate that only another one knows.
    fn nameless(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let ty::Adt(..) = ty.kind() else { return None };
        if self.exposed_as(ty).is_some() {
            return None;
        }
        ty.walk().filter_map(|part| part.as_type()).find(|part| {
            let Some(adt) = part.ty_adt_def().filter(|adt| !adt.did().is_local()) else { return false };
            let item = adt.did();
            !self.paths.contains_key(&item)
                && !self.has_global_allocator(*part)
                && name_here(self.tcx, &path_in(self.tcx, item).0).is_none()
        })
    }

    /// Whether Rust can make a value of the type by itself.
    fn has_default(&self, ty: Ty<'tcx>) -> bool {
        let env = TypingEnv::fully_monomorphized();
        let default = self.tcx.get_diagnostic_item(sym::Default);
        default.is_some_and(|default| generic::implements(self.tcx, env, default, ty))
    }

    fn add_foreign(&self, ty: Ty<'tcx>, foreign: Foreign, added: &mut Added<'tcx>) {
        if self.data.borrow_mut().foreign.insert(ty, foreign).is_none() {
            added.foreign.push(ty);
        }
    }

    /// A key of a map or an element of a set.
    fn key(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Result<Box<Data>, NotData<'tcx>> {
        let key = self.look(ty, added)?;
        let mut known = self.data.borrow_mut();
        let mut named = HashSet::new();
        if !known.can_be_key(&key, &mut named) {
            return Err(NotData { ty, why: NO_KEY, path: Vec::new() });
        }
        for (_, definition) in &mut known.definitions {
            definition.is_key |= named.contains(&definition.name);
        }
        Ok(Box::new(key))
    }

    fn look_adt(
        &self,
        ty: Ty<'tcx>,
        adt: AdtDef<'tcx>,
        args: GenericArgsRef<'tcx>,
        added: &mut Added<'tcx>,
    ) -> Result<Data, NotData<'tcx>> {
        let tcx = self.tcx;
        if let Some(name) = self.data.borrow().names.get(&ty) {
            return Ok(Data::Named(name.clone()));
        }
        let refuse = |why| Err(NotData { ty, why, path: Vec::new() });
        let exposed = self.exposed_as(ty);
        if args.regions().next().is_some() {
            return refuse("has a lifetime parameter, so it holds a borrow");
        }
        if exposed.is_none()
            && let Some(map) = self.look_map(ty, added)
        {
            return map;
        }
        let refused = if erased::parameter(tcx, ty).is_some() {
            Some(
                "is a value of Blood, which crosses alone, in an `Option`, a tuple or an array, and in a `Vec` of those by \
                 value: a struct or a map that holds one does not cross",
            )
        } else if adt.is_union() {
            Some("is a union")
        } else if adt.repr().packed() {
            Some(PACKED)
        } else if !self.is_nameable(adt) {
            Some("is private to its crate")
        } else if adt.has_dtor(tcx) {
            Some("does something when it is dropped, so a copy is not the same")
        } else if adt.is_struct() && adt.non_enum_variant().fields.iter().any(|f| !f.vis.is_public()) {
            Some(HIDES)
        } else if adt.variants().iter().any(|v| v.is_field_list_non_exhaustive()) {
            Some("is `#[non_exhaustive]`, so no other crate can make one")
        } else if adt.variants().is_empty() {
            Some("has no variants, so there is no value of it")
        } else {
            None
        };
        if let Some(why) = refused {
            return refuse(why);
        }
        let is_reached = {
            let mut known = self.data.borrow_mut();
            if exposed.is_none() && known.reaching && !known.reached.contains(&adt.did()) {
                known.reached.push(adt.did());
            }
            known.reaching || self.generic_data.contains(&adt.did())
        };
        if exposed.is_none() && !is_reached {
            return refuse(self.how_to_expose(adt.did()));
        }
        if adt.is_variant_list_non_exhaustive() && !is_reached && exposed.is_none_or(|t| !t.is_open()) {
            return refuse("is `#[non_exhaustive]`: only a type marked as `data` may hold it");
        }

        // The name first, because the fields may lead back here.
        let mut name = exposed.map_or(tcx.item_name(adt.did()), |t| t.name).to_string();
        for arg in args.types().filter(|_| exposed.is_none()) {
            let part = self.look(arg, added)?;
            name = format!("{name}_{}", part.name());
        }
        // An argument may have led back here, too, and then all is done.
        if self.data.borrow().names.contains_key(&ty) {
            return Ok(Data::Named(name));
        }
        self.data.borrow_mut().names.insert(ty, name.clone());
        added.names.push(ty);
        let mut variants = Vec::new();
        for variant in adt.variants() {
            let mut fields = Vec::new();
            for field in &variant.fields {
                let field_type = field.ty(tcx, args);
                let field_type = tcx
                    .try_normalize_erasing_regions(TypingEnv::fully_monomorphized(), field_type)
                    .unwrap_or(field_type);
                let data = self.look(field_type, added).map_err(|mut why| {
                    let owner = tcx.item_name(adt.did());
                    why.path.push(if adt.is_enum() {
                        format!("{owner}::{}.{}", variant.name, field.name)
                    } else {
                        format!("{owner}.{}", field.name)
                    });
                    self.data.borrow_mut().refused.insert(ty, why.clone());
                    why
                })?;
                fields.push((field.name.to_string(), field.ident(tcx).to_string(), data));
            }
            let ident = if adt.is_enum() { variant.ident(tcx).to_string() } else { String::new() };
            variants.push(Variant { name: variant.name.to_string(), ident, fields });
        }
        let definition = Definition {
            name: name.clone(),
            source: self.source(ty),
            is_enum: adt.is_enum(),
            variants,
            is_open: adt.is_variant_list_non_exhaustive() && !adt.did().is_local(),
            is_flat: self.is_flat(ty, &Data::Named(name.clone())),
            is_recursive: false,
            is_key: false,
        };
        self.data.borrow_mut().definitions.push((ty, definition));
        Ok(Data::Named(name))
    }

    /// Whether a list of these crosses as one block, in both directions. The two languages then have the same bytes for
    /// each.
    fn is_flat(&self, ty: Ty<'tcx>, data: &Data) -> bool {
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

    /// The type as a map, if it behaves like one: a loop over `&T` gives `(&K, &V)`, and `T` can be collected from
    /// `(K, V)`. That is what `serde_json::Map` and `indexmap::IndexMap` have in common.
    fn look_map(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Option<Result<Data, NotData<'tcx>>> {
        let tcx = self.tcx;
        let env = TypingEnv::fully_monomorphized();
        let into_iterator = tcx.get_diagnostic_item(sym::IntoIterator)?;
        let from_iterator = tcx.get_diagnostic_item(sym::FromIterator)?;
        let (infcx, param_env) = tcx.infer_ctxt().build_with_typing_env(env);
        let by_ref = Ty::new_imm_ref(tcx, tcx.lifetimes.re_erased, ty);
        if !infcx.type_implements_trait(into_iterator, [by_ref], param_env).must_apply_modulo_regions() {
            return None;
        }
        let item = tcx
            .associated_items(into_iterator)
            .in_definition_order()
            .find(|item| item.name() == sym::Item)?
            .def_id;
        let entry = Ty::new_projection(tcx, item, [by_ref]);
        let entry = tcx.try_normalize_erasing_regions(env, entry).ok()?;
        let ty::Tuple(parts) = entry.kind() else { return None };
        let [key, value] = parts[..] else { return None };
        let (ty::Ref(_, key, _), ty::Ref(_, value, _)) = (key.kind(), value.kind()) else { return None };
        let (key, value) = (*key, *value);
        let pair = Ty::new_tup(tcx, &[key, value]);
        if !infcx.type_implements_trait(from_iterator, [ty, pair], param_env).must_apply_modulo_regions() {
            return None;
        }
        // Before the parts: the value may hold the map.
        let foreign =
            Foreign::Map { source: self.source(ty), key: self.source(key), value: self.source(value) };
        self.add_foreign(ty, foreign, added);
        Some(
            self.key(key, added).and_then(|key| {
                Ok(Data::Map { key, value: Box::new(self.look(value, added)?), sorted: false })
            }),
        )
    }

    pub(super) fn has_global_allocator(&self, allocator: Ty<'tcx>) -> bool {
        allocator.ty_adt_def().is_some_and(|a| self.tcx.is_lang_item(a.did(), LangItem::GlobalAlloc))
    }

    /// The type as the wrappers write it.
    pub(super) fn source(&self, ty: Ty<'tcx>) -> String {
        // With the type parameters of the function that it stands in.
        if let Some(object) = self.object(ty) {
            return object.path;
        }
        match *ty.kind() {
            ty::Tuple(parts) => {
                format!("({})", parts.iter().map(|part| self.source(part) + ",").collect::<String>())
            }
            ty::Array(of, len) => {
                format!("[{}; {}]", self.source(of), self.array_len(len).unwrap_or(0))
            }
            ty::Adt(adt, args) => {
                if let Some(ExposedType { alias: Some(alias), .. }) = self.exposed_as(ty)
                    && let Some(path) = self.paths.get(alias)
                {
                    return path.clone();
                }
                let path = match self.paths.get(&adt.did()) {
                    Some(path) => path.clone(),
                    None => path_of(self.tcx, adt.did()),
                };
                let args = args.iter().filter_map(|arg| match arg.kind() {
                    ty::GenericArgKind::Lifetime(_) => Some("'static".to_string()),
                    // The wrappers have no name for the global allocator, and need none.
                    ty::GenericArgKind::Type(ty) if self.has_global_allocator(ty) => None,
                    ty::GenericArgKind::Type(ty) => Some(self.source(ty)),
                    ty::GenericArgKind::Const(value) => Some(value.to_string()),
                });
                let args: Vec<_> = args.collect();
                if args.is_empty() { path } else { format!("{path}<{}>", args.join(", ")) }
            }
            _ => ty.to_string(),
        }
    }
}

/// The path of a type of another crate.
pub(super) fn path_of(tcx: TyCtxt<'_>, item: DefId) -> String {
    let (krate, rest) = path_in(tcx, item);
    format!("::{}::{rest}", name_here(tcx, &krate).unwrap_or(krate))
}

/// The crate through which the item can be reached, and its path there.
fn path_in(tcx: TyCtxt<'_>, item: DefId) -> (String, String) {
    let path = with_no_trimmed_paths!(tcx.def_path_str(item));
    let (krate, rest) = path.split_once("::").expect("a type of another crate");
    (krate.into(), rest.into())
}

/// What the crate that is compiled calls the crate `name`, if it depends on that one itself. Only then can the wrappers
/// name it.
fn name_here(tcx: TyCtxt<'_>, name: &str) -> Option<String> {
    if ["std", "core", "alloc"].contains(&name) {
        return Some(name.into());
    }
    // The name of a library's file has a number that no other one has. There can be two versions of one crate.
    let stem = |path: &std::path::Path| path.file_stem().map(ToOwned::to_owned);
    let named = tcx.crates(()).iter().filter(|krate| tcx.crate_name(**krate).as_str() == name);
    let files: Vec<_> =
        named.flat_map(|krate| tcx.used_crate_source(*krate).paths().filter_map(|p| stem(p))).collect();
    let is_it = |path: &std::path::Path| stem(path).is_some_and(|stem| files.contains(&stem));
    let mut externs = tcx.sess.opts.externs.iter();
    let found =
        externs.find(|(_, entry)| entry.files().into_iter().flatten().any(|file| is_it(file.original())));
    found.map(|(name, _)| name.clone())
}

impl ExposedType {
    /// Whether it may be an enum to which its crate can add variants.
    fn is_open(&self) -> bool {
        self.is_data || matches!(self.methods, Methods::None)
    }
}

impl Foreign {
    pub fn source(&self) -> &str {
        match self {
            Foreign::Map { source, .. } | Foreign::StandIn { source, .. } => source,
        }
    }
}

impl Data {
    /// What stands for this type in the name of a type that has it as an argument.
    fn name(&self) -> String {
        match self {
            Data::Unit => "Unit".into(),
            Data::Scalar(name) => name.to_string(),
            Data::String => "String".into(),
            Data::List { of, .. } => format!("Vec_{}", of.name()),
            Data::Boxed(of) => format!("Box_{}", of.name()),
            Data::Option(of) => format!("Option_{}", of.name()),
            Data::Result(ok, error) => format!("Result_{}_{}", ok.name(), error.name()),
            Data::Tuple(parts) => {
                format!("Tuple{}_{}", parts.len(), parts.iter().map(Data::name).collect::<Vec<_>>().join("_"))
            }
            Data::Array(of, len) => format!("Array{len}_{}", of.name()),
            Data::Map { key, value, .. } => format!("Map_{}_{}", key.name(), value.name()),
            Data::Set { of, .. } => format!("Set_{}", of.name()),
            Data::Named(name) => name.clone(),
        }
    }
}

/// The part of the collector that this module uses.
pub(super) type Cell<'tcx> = RefCell<DataTypes<'tcx>>;
/// Generic types that a type marked as `data` reaches.
pub(super) type Generics = HashSet<DefId>;
