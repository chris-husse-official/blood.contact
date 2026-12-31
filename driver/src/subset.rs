//! What the consumer crate exposes: describes each marked item, or refuses it.
//!
//! The description holds no compiler types, so it outlives the analysis run.

mod futures;

use crate::marks::{self, ExposedType, Methods};
use rustc_ast::expand::allocator::AllocatorKind;
use rustc_hir::LangItem;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LOCAL_CRATE};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_infer::infer::outlives::env::OutlivesEnvironment;
use rustc_middle::middle::stability::EvalResult;
use rustc_middle::ty::{self, AdtDef, FnSig, Region, TraitRef, Ty, TyCtxt, TypingEnv};
use rustc_span::{DUMMY_SP, Span, kw, sym};
use rustc_target::spec::Os;
use rustc_trait_selection::infer::InferCtxtExt;
use rustc_trait_selection::regions::OutlivesEnvironmentBuildExt;
use rustc_trait_selection::traits::query::evaluate_obligation::InferCtxtExt as _;
use rustc_trait_selection::traits::{Obligation, ObligationCause, ObligationCtxt};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub struct Crate {
    pub name: String,
    pub target: String,
    /// Each is a [`Shape::Plain`], a [`Shape::Object`] or a [`Shape::Message`].
    pub types: Vec<Shape>,
    pub functions: Vec<Function>,
    /// Whether a buffer of scalars is a block of `malloc`, which `free` can end. Rust's own allocator uses
    /// `malloc` on every Unix, and on wasm; elsewhere, or if a crate brings a `#[global_allocator]`, nobody knows.
    pub uses_malloc: bool,
    /// Rust's own allocator for this target is not `malloc`, so the wrappers bring one that is.
    pub needs_allocator: bool,
    pub skipped: Vec<Skipped>,
}

/// A public method of an exposed type that Blood does not get.
pub struct Skipped {
    /// `Type::method`, by the type's name in Blood
    pub item: String,
    pub reason: String,
}

/// How a Rust type crosses.
#[derive(Clone)]
pub enum Shape {
    /// By its Rust name.
    Scalar(&'static str),
    /// `&str`
    Str,
    /// `&[T]`, `&mut [T]`
    Slice { mutable: bool, element: Box<Shape> },
    /// An owned `String`: a pointer, a length and a capacity
    String,
    /// The same for a `Vec` of these scalars
    Vec(&'static str),
    /// An error of which only the text crosses, as a `String`
    Message { name: String, has_display: bool },
    /// Crosses as words, field by field.
    Plain(Plain),
    /// Opaque: stays in storage that Blood owns; its address crosses.
    Object(Object),
    /// `&T`, `&mut T` of a plain value or an object
    Ref { mutable: bool, to: Box<Shape> },
}

impl Shape {
    /// Whether such a value may own a buffer.
    pub fn owns_buffer(&self) -> bool {
        match self {
            Shape::String | Shape::Vec(_) | Shape::Message { .. } => true,
            Shape::Plain(plain) => {
                plain.variants.iter().flat_map(|v| &v.fields).any(|f| f.shape.owns_buffer())
            }
            Shape::Ref { to, .. } => to.owns_buffer(),
            Shape::Scalar(_) | Shape::Str | Shape::Slice { .. } | Shape::Object(_) => false,
        }
    }
}

#[derive(Clone)]
pub struct Plain {
    pub kind: PlainKind,
    /// One, except for an enum or `Option`.
    pub variants: Vec<Variant>,
}

#[derive(Clone)]
pub enum PlainKind {
    Unit,
    Struct(String),
    Enum(String),
    Option,
}

#[derive(Clone)]
pub struct Variant {
    pub name: String,
    /// As the wrappers write it: the variant's path, or the struct's.
    pub path: String,
    pub fields: Vec<Field>,
}

#[derive(Clone)]
pub struct Field {
    pub name: String,
    /// The name as Rust source, which differs for `r#type`.
    pub ident: String,
    pub shape: Shape,
}

#[derive(Clone)]
pub struct Object {
    pub name: String,
    /// As the wrappers write the type. A lifetime is `'static` there, because a wrapper is no place to check it:
    /// Blood does that, with what the view says about each function.
    pub path: String,
    pub size: u64,
    /// The wrapper that drops it. A `Copy` type has none: Blood keeps its bytes inline and copies them.
    pub drop_symbol: Option<String>,
    /// Whether the type is `Send`, and whether it is `Sync`, each for every lifetime.
    pub send: bool,
    pub sync: bool,
}

pub struct Function {
    pub owner: Option<String>,
    pub name: String,
    pub path: String,
    pub symbol: String,
    pub parameters: Vec<(String, Shape)>,
    /// The result, or `T` of a `Result<T, E>`.
    pub result: Shape,
    pub error: Option<Shape>,
    /// The parameter that the result borrows from, or whose own borrow it passes on. Only a `Copy` value passes
    /// one on, and nothing borrows from the value itself, so the parameter's type tells which of the two it is.
    pub borrows: Option<usize>,
    /// Only for a function that returns a future. `result` and `error` are what the future gives.
    pub awaited: Option<Awaited>,
}

pub struct Awaited {
    /// The path of the function that runs the future to its end.
    pub block_on: String,
    pub start: Option<Start>,
}

/// The other way to call such a function: the future goes on by itself while Blood does something else.
pub struct Start {
    /// The path of the function that hands a future to the runtime.
    pub spawn: String,
    /// The type of the operation in Blood.
    pub type_name: String,
    /// The wrapper that starts it, and the one that waits for its result.
    pub symbol: String,
    pub wait: String,
    /// The parameters that the operation borrows until it has ended. It has copies of all others.
    pub lent: Vec<usize>,
}

impl Function {
    fn blood_name(&self) -> String {
        self.owner.iter().chain([&self.name]).map(String::as_str).collect::<Vec<_>>().join("::")
    }
}

/// Describes the crate. Everything that cannot cross is reported as a compile error, or as skipped if the
/// mark allows that.
pub fn collect(tcx: TyCtxt<'_>) -> Crate {
    let marked = marks::collect(tcx);
    tcx.dcx().abort_if_errors();
    let mut collector = Collector {
        tcx,
        prefix: format!("__blood_{}", tcx.crate_name(LOCAL_CRATE)),
        paths: paths_from_root(tcx),
        types: &marked.types,
        functions: &marked.functions,
        runtime: Default::default(),
        symbols: HashMap::new(),
        objects: HashMap::new(),
        messages: HashMap::new(),
        skipped: Vec::new(),
    };
    collector.check_runtime(&marked);
    // In this order because each step relies on what the one before has checked.
    marked.types.iter().enumerate().for_each(|(i, _)| collector.check_type(i));
    tcx.dcx().abort_if_errors();
    let mut types: Vec<_> = marked.types.iter().filter_map(|t| collector.exposed_type(t)).collect();
    tcx.dcx().abort_if_errors();
    let mut functions = Vec::new();
    for t in &marked.types {
        functions.extend(collector.methods(t));
    }
    for &item in &marked.functions {
        match collector.function(item, None) {
            Ok(function) => functions.push(function),
            Err(why) => {
                let message = format!("cannot be exposed: {why}. Change the function, or remove its mark");
                collector.error(tcx.def_span(item), &tcx.def_path_str(item), &message);
            }
        }
    }
    collector.check_lenders(&functions);
    let messages = functions.iter().filter_map(|f: &Function| match &f.error {
        Some(message @ Shape::Message { name, .. }) => Some((name, message.clone())),
        _ => None,
    });
    types.extend(messages.collect::<BTreeMap<_, _>>().into_values());
    let is_unix = tcx.sess.target.families.iter().any(|f| f == "unix");
    let is_wasm = tcx.sess.target.is_like_wasm;
    let mut krate = Crate {
        name: tcx.crate_name(LOCAL_CRATE).to_string(),
        target: tcx.sess.opts.target_triple.tuple().to_string(),
        uses_malloc: (is_unix || is_wasm) && tcx.allocator_kind(()) != Some(AllocatorKind::Global),
        // WASI has a C library, and Rust uses its `malloc`.
        needs_allocator: is_wasm && tcx.sess.target.os == Os::Unknown,
        types,
        functions,
        skipped: collector.skipped,
    };
    futures::check_names(&mut krate);
    krate
}

/// A path for every type and function that code in a child module of the crate root can name.
fn paths_from_root(tcx: TyCtxt<'_>) -> HashMap<DefId, String> {
    let mut paths = HashMap::new();
    let mut modules = VecDeque::from([(CRATE_DEF_ID, "crate".to_string())]);
    while let Some((module, module_path)) = modules.pop_front() {
        for child in tcx.module_children_local(module) {
            let Res::Def(kind, item) = child.res else { continue };
            if !matches!(kind, DefKind::Struct | DefKind::Enum | DefKind::Fn | DefKind::Mod)
                || !child.vis.is_accessible_from(CRATE_DEF_ID, tcx)
                || child.ident.name == kw::Underscore
                || paths.contains_key(&item)
            {
                continue;
            }
            let path = format!("{module_path}::{}", child.ident);
            if let (DefKind::Mod, Some(module)) = (kind, item.as_local()) {
                modules.push_back((module, path.clone()));
            }
            paths.insert(item, path);
        }
    }
    paths
}

/// Whether the method or the `impl` it stands in is `#[doc(hidden)]`.
fn is_hidden(tcx: TyCtxt<'_>, method: DefId) -> bool {
    tcx.is_doc_hidden(method) || tcx.is_doc_hidden(tcx.parent(method))
}

/// Why a type cannot cross. Printed only when it is reported: rustc wants short type names in errors only.
struct Refusal<'tcx> {
    ty: Ty<'tcx>,
    why: &'static str,
}

const UNSUPPORTED: &str = "cannot cross to Blood";

struct Collector<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    /// What every symbol of this crate starts with.
    prefix: String,
    paths: HashMap<DefId, String>,
    types: &'a [ExposedType],
    /// The exposed free functions.
    functions: &'a [DefId],
    runtime: futures::Runtime,
    /// Every symbol so far, with the item it is for and where to report that one.
    symbols: HashMap<String, (String, Span)>,
    /// The opaque types, once [`Self::exposed_type`] has described them.
    objects: HashMap<DefId, Object>,
    /// The names of the errors that cross as text, each with its type, if it has one of that name, and the
    /// first function that returns it.
    messages: HashMap<String, (Option<DefId>, String)>,
    skipped: Vec<Skipped>,
}

impl<'tcx> Collector<'_, 'tcx> {
    fn error(&self, span: Span, item: &str, message: &str) {
        self.tcx.dcx().span_err(span, format!("`{item}` {message}"));
    }

    fn exposed(&self, item: DefId) -> Option<&ExposedType> {
        self.types.iter().find(|t| t.item == item)
    }

    /// The symbol of the wrapper `name` for `item`, or why there can be none.
    fn symbol(&mut self, name: &str, item: String, span: Span) -> Result<String, String> {
        let symbol = format!("{}__{name}", self.prefix);
        if !symbol.is_ascii() {
            return Err(format!("its wrapper would be the symbol `{symbol}`, which is not ASCII"));
        }
        if let Some((other, _)) = self.symbols.get(&symbol) {
            return Err(format!("its wrapper would be `{symbol}`, and `{other}` has that one already"));
        }
        self.symbols.insert(symbol.clone(), (item, span));
        Ok(symbol)
    }

    // ---- types

    /// What has to hold before [`Self::plain`] and [`Self::shape`] may look at the `i`-th exposed type.
    fn check_type(&self, i: usize) {
        let (tcx, t) = (self.tcx, &self.types[i]);
        let error = |message: &str| self.error(t.span, t.name.as_str(), message);
        let generics = tcx.generics_of(t.item);
        if generics.requires_monomorphization(tcx) {
            error("is generic: Blood can only see types without parameters");
        } else if generics.count() > 1 {
            error("has more than one lifetime parameter, and a value in Blood borrows from one owner");
        } else if !generics.is_empty() && self.holds_exclusive_borrow(t.item) {
            error(
                "has a lifetime parameter and holds a `&mut`. Its value has to be the only one to use what it \
                 borrows, and Blood lends an object to be read by others meanwhile",
            );
        }
        if !self.paths.contains_key(&t.item) {
            error("cannot be named from the crate root: make its module public or re-export it");
        }
        for other in &self.types[..i] {
            if other.item == t.item {
                error(&format!("is already exposed as `{}`: Blood needs one name for it", other.name));
            } else if other.name == t.name {
                let path = tcx.def_path_str(other.item);
                error(&format!("has the same name in Blood as `{path}`: rename one"));
            }
        }
    }

    /// Whether a value of the type holds a `&mut` anywhere, private fields and other crates included. What is
    /// behind a trait object does not show; there, it helps that nothing borrows from a `&mut` parameter.
    fn holds_exclusive_borrow(&self, item: DefId) -> bool {
        let tcx = self.tcx;
        let (mut seen, mut todo) = (HashSet::from([item]), vec![item]);
        while let Some(item) = todo.pop() {
            for field in tcx.adt_def(item).all_fields() {
                let mut parts = tcx.type_of(field.did).instantiate_identity().walk();
                while let Some(part) = parts.next() {
                    match part.as_type().map(|ty| ty.kind()) {
                        Some(ty::Ref(_, _, mutability)) if mutability.is_mut() => return true,
                        // These name types that the value does not hold.
                        Some(ty::FnPtr(..) | ty::Dynamic(..)) => parts.skip_current_subtree(),
                        Some(ty::Adt(adt, _)) if seen.insert(adt.did()) => todo.push(adt.did()),
                        _ => {}
                    }
                }
            }
        }
        false
    }

    /// Whether the type has the trait for every lifetime, and not only for `'static`.
    fn implements(&self, item: DefId, ty: Ty<'tcx>, trait_: DefId) -> bool {
        let tcx = self.tcx;
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::non_body_analysis(tcx, item));
        // An answer that needs infinitely many steps is an error of the build in the check below, and "no" in this one.
        let bound = Obligation::new(tcx, ObligationCause::dummy(), env, TraitRef::new(tcx, trait_, [ty]));
        if !infcx.evaluate_obligation(&bound).is_ok_and(|said| said.may_apply()) {
            return false;
        }
        let ocx = ObligationCtxt::new(&infcx);
        ocx.register_obligation(bound);
        ocx.evaluate_obligations_error_on_ambiguity().is_empty()
            && ocx.resolve_regions(CRATE_DEF_ID, env, []).is_empty()
    }

    fn exposed_type(&mut self, t: &ExposedType) -> Option<Shape> {
        let (tcx, env) = (self.tcx, TypingEnv::fully_monomorphized());
        let ty = tcx.type_of(t.item).instantiate_identity();
        if let Some(plain) = self.plain(ty) {
            return Some(plain);
        }
        let refuse = |this: &Self, message: &str| {
            this.error(t.span, t.name.as_str(), message);
            None
        };
        let is_copy = self.implements(t.item, ty, tcx.require_lang_item(LangItem::Copy, DUMMY_SP));
        let send = tcx.get_diagnostic_item(sym::Send).expect("a trait of the standard library");
        let send = self.implements(t.item, ty, send);
        let sync = self.implements(t.item, ty, tcx.require_lang_item(LangItem::Sync, DUMMY_SP));
        let ty = tcx.erase_and_anonymize_regions(ty);
        if !ty.is_sized(tcx, env) {
            return refuse(self, "has no fixed size, so Blood cannot store it");
        }
        let layout = match tcx.layout_of(env.as_query_input(ty)) {
            Ok(layout) => layout,
            Err(e) => return refuse(self, &format!("has no layout: {e}")),
        };
        let align = layout.align.abi.bytes();
        if align > 8 {
            return refuse(self, &format!("is aligned to {align} bytes, and Blood's storage to 8"));
        }
        let mut drop_symbol = None;
        if !is_copy {
            match self.symbol(&format!("{}__drop", t.name), t.name.to_string(), t.span) {
                Ok(symbol) => drop_symbol = Some(symbol),
                Err(why) => return refuse(self, &format!("cannot be exposed: {why}. Rename it")),
            }
        }
        let lifetime = if tcx.generics_of(t.item).is_empty() { "" } else { "<'static>" };
        let (name, path) = (t.name.to_string(), format!("{}{lifetime}", self.paths[&t.item]));
        let object = Object { name, path, size: layout.size.bytes(), drop_symbol, send, sync };
        self.objects.insert(t.item, object.clone());
        Some(Shape::Object(object))
    }

    /// A type that crosses as words, together with the texts and lists that it owns.
    fn plain(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let mut unexposed = Vec::new();
        self.data(ty, &mut unexposed).filter(|_| unexposed.is_empty())
    }

    /// What [`Self::plain`] would be if the types in `unexposed` were exposed, too. This is the same on every
    /// target, so it may not ask for a layout. It descends only into what a value holds in place, never into
    /// the elements of a list, so it ends for recursive types.
    fn data(&self, ty: Ty<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
        if let Some(name) = scalar(ty) {
            return Some(Shape::Scalar(name));
        }
        match *ty.kind() {
            ty::Tuple(fields) if fields.is_empty() => {
                let unit = Variant { name: String::new(), path: "()".into(), fields: Vec::new() };
                Some(Shape::Plain(Plain { kind: PlainKind::Unit, variants: vec![unit] }))
            }
            ty::Adt(adt, args) if self.is_option(adt) => Some(option(self.data(args.type_at(0), unexposed)?)),
            ty::Adt(adt, _) if self.is_string(adt) => Some(Shape::String),
            ty::Adt(adt, args) if self.is_vec(adt) => {
                // The take function frees the buffer with the global allocator.
                let allocator = args.type_at(1).ty_adt_def()?;
                let is_global = self.tcx.is_lang_item(allocator.did(), LangItem::GlobalAlloc);
                scalar(args.type_at(0)).filter(|_| is_global).map(Shape::Vec)
            }
            ty::Adt(adt, _) => self.data_adt(adt, unexposed),
            _ => None,
        }
    }

    fn data_adt(&self, adt: AdtDef<'tcx>, unexposed: &mut Vec<DefId>) -> Option<Shape> {
        let tcx = self.tcx;
        // What has a lifetime holds a borrow somewhere, and that is no data.
        let has_lifetime = !tcx.generics_of(adt.did()).is_empty();
        if has_lifetime || adt.has_dtor(tcx) || adt.is_variant_list_non_exhaustive() {
            return None;
        }
        let (name, path) = match self.exposed(adt.did()) {
            Some(exposed) => (exposed.name.to_string(), self.paths[&adt.did()].clone()),
            None if adt.is_union() || !self.is_nameable(adt) => return None,
            None => {
                unexposed.push(adt.did());
                Default::default()
            }
        };
        let mut variants = Vec::new();
        for variant in adt.variants() {
            if variant.is_field_list_non_exhaustive() {
                return None;
            }
            let mut fields = Vec::new();
            for field in &variant.fields {
                if !adt.is_enum() && !field.vis.is_public() {
                    return None;
                }
                let shape = self.data(tcx.type_of(field.did).instantiate_identity(), unexposed)?;
                fields.push(Field {
                    name: field.name.to_string(),
                    ident: field.ident(tcx).to_string(),
                    shape,
                });
            }
            let path = if adt.is_enum() { format!("{path}::{}", variant.ident(tcx)) } else { path.clone() };
            variants.push(Variant { name: variant.name.to_string(), path, fields });
        }
        let kind = if adt.is_enum() { PlainKind::Enum(name) } else { PlainKind::Struct(name) };
        Some(Shape::Plain(Plain { kind, variants }))
    }

    /// Any type a signature may mention somewhere. [`Self::parameter`], [`Self::result`] and
    /// [`Self::error_type`] decide what may stand where.
    fn shape(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        if let Some(plain) = self.plain(ty) {
            return Ok(plain);
        }
        let refuse = |why| Err(Refusal { ty, why });
        match *ty.kind() {
            ty::Ref(_, to, mutability) => {
                let mutable = mutability.is_mut();
                match *to.kind() {
                    ty::Str if !mutable => Ok(Shape::Str),
                    ty::Str => refuse(UNSUPPORTED),
                    ty::Slice(element) => {
                        Ok(Shape::Slice { mutable, element: Box::new(self.element(element)?) })
                    }
                    _ => match self.shape(to)? {
                        to @ (Shape::Plain(_) | Shape::Object(_) | Shape::String | Shape::Vec(_)) => {
                            Ok(Shape::Ref { mutable, to: Box::new(to) })
                        }
                        _ => refuse(UNSUPPORTED),
                    },
                }
            }
            ty::Adt(adt, args) if self.is_option(adt) => Ok(option(self.shape(args.type_at(0))?)),
            ty::Adt(adt, args) => match self.objects.get(&adt.did()) {
                Some(object) => Ok(Shape::Object(object.clone())),
                None if adt.did().is_local() => refuse(self.how_to_expose(adt.did())),
                // Only these can be exposed at all.
                None if args.len() == args.regions().count() && args.len() < 2 && !adt.is_union() => {
                    if self.is_nameable(adt) {
                        refuse(self.how_to_expose(adt.did()))
                    } else {
                        refuse("is private to its crate, so it cannot be exposed to Blood")
                    }
                }
                None => refuse(UNSUPPORTED),
            },
            _ => refuse(UNSUPPORTED),
        }
    }

    /// Whether a consumer crate has a path to the type, or can get one.
    fn is_nameable(&self, adt: AdtDef<'tcx>) -> bool {
        adt.did().is_local() || self.tcx.visible_parent_map(()).contains_key(&adt.did())
    }

    fn how_to_expose(&self, item: DefId) -> &'static str {
        if item.is_local() {
            "is not visible to Blood: mark it `#[blood::visible]`"
        } else {
            "is not exposed to Blood: re-export it with `#[blood::expose] pub use`"
        }
    }

    fn is_string(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_lang_item(adt.did(), LangItem::String)
    }

    fn is_vec(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Vec, adt.did())
    }

    fn is_option(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Option, adt.did())
    }

    /// The element of a slice, which both languages read in place.
    fn element(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let plain = self.plain(ty).filter(|shape| !shape.owns_buffer());
        let why = match plain {
            Some(shape) if self.c_layout(ty).is_some_and(|(size, _)| size > 0) => return Ok(shape),
            Some(Shape::Plain(Plain { kind: PlainKind::Struct(_), .. })) => {
                "is not laid out as in C, so Blood cannot read a slice of it: add `#[repr(C)]` and use only \
                 fixed-size scalars and such structs as fields"
            }
            _ => "cannot be the element of a slice",
        };
        Err(Refusal { ty, why })
    }

    /// Size and alignment, if the type has the layout that C gives its fields in declaration order.
    fn c_layout(&self, ty: Ty<'tcx>) -> Option<(u64, u64)> {
        let layout = self.tcx.layout_of(TypingEnv::fully_monomorphized().as_query_input(ty)).ok()?;
        let (size, align) = (layout.size.bytes(), layout.align.abi.bytes());
        match *ty.kind() {
            // In Blood these have 64 bits on every target.
            ty::Int(ty::IntTy::Isize) | ty::Uint(ty::UintTy::Usize) => (size == 8).then_some((size, align)),
            ty::Bool | ty::Int(_) | ty::Uint(_) | ty::Float(_) => Some((size, align)),
            ty::Adt(adt, _) if adt.is_struct() => {
                let (mut end, mut max_align) = (0u64, 1);
                for (i, field) in adt.non_enum_variant().fields.iter().enumerate() {
                    let (size, align) = self.c_layout(self.tcx.type_of(field.did).instantiate_identity())?;
                    let offset = end.next_multiple_of(align);
                    if layout.fields.offset(i).bytes() != offset {
                        return None;
                    }
                    end = offset + size;
                    max_align = align.max(max_align);
                }
                (end.next_multiple_of(max_align) == size && max_align == align).then_some((size, align))
            }
            _ => None,
        }
    }

    // ---- functions

    fn methods(&mut self, t: &ExposedType) -> Vec<Function> {
        let tcx = self.tcx;
        let impls = tcx.inherent_impls(t.item).iter();
        let items = impls.flat_map(|i| tcx.associated_items(*i).in_definition_order());
        let methods: Vec<_> = items.filter(|f| f.is_fn() && tcx.visibility(f.def_id).is_public()).collect();
        if let Methods::Listed(names) = &t.methods {
            for name in names.iter().filter(|n| methods.iter().all(|m| m.name() != n.name)) {
                let message = format!(
                    "has no public method `{name}` of its own. A method of a trait is reached through a \
                     free function"
                );
                self.error(name.span, t.name.as_str(), &message);
            }
        }

        let no_self = self.why_no_self(t);
        let (mut functions, mut left_out) = (Vec::new(), Vec::new());
        for method in methods {
            let no_self = no_self.as_ref().filter(|_| method.is_method());
            let item = format!("{}::{}", t.name, method.name());
            // Where to report a method that has to cross, and what to do about it.
            let required = match &t.methods {
                Methods::All if marks::is_marked(tcx, method.def_id, "skip") => {
                    self.skipped.push(Skipped { item, reason: "marked `blood::skip`".into() });
                    continue;
                }
                Methods::All => {
                    let fix = match no_self {
                        Some(_) => "Or skip the method with `#[blood::skip]`",
                        None => "Change the method, or skip it with `#[blood::skip]`",
                    };
                    Some((tcx.def_span(method.def_id), fix))
                }
                Methods::Possible if is_hidden(tcx, method.def_id) => {
                    let reason = "the crate hides it from its documentation".into();
                    left_out.push(Skipped { item, reason });
                    continue;
                }
                Methods::Possible => None,
                Methods::Listed(names) => match names.iter().find(|n| n.name == method.name()) {
                    Some(name) => Some((
                        name.span,
                        match no_self {
                            Some(_) => "Or take it out of `methods`",
                            None => {
                                "Take it out of `methods`, and write a free function around it if Blood needs it"
                            }
                        },
                    )),
                    None => {
                        self.skipped
                            .push(Skipped { item, reason: "not in the list of `blood::expose`".into() });
                        continue;
                    }
                },
            };
            let function = match no_self {
                Some(why) => Err(why.clone()),
                None => self.function(method.def_id, Some(t)),
            };
            match (function, required) {
                (Ok(function), _) => functions.push(function),
                (Err(why), Some((span, fix))) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. {fix}"));
                }
                (Err(reason), None) => left_out.push(Skipped { item, reason }),
            }
        }
        if !left_out.is_empty() {
            let message = format!("Blood does not get these methods of `{}`", t.name);
            let mut note = tcx.dcx().struct_span_note(t.span, message);
            left_out.iter().for_each(|s| {
                note.note(format!("`{}`: {}", s.item, s.reason));
            });
            note.emit();
        }
        self.skipped.extend(left_out);
        functions
    }

    /// Why no method of the type can take `self`, and what helps, if it is plain and owns a text or a list.
    fn why_no_self(&self, t: &ExposedType) -> Option<String> {
        let shape = self.plain(self.tcx.type_of(t.item).instantiate_identity())?;
        if !shape.owns_buffer() {
            return None;
        }
        let is_enum = self.tcx.def_kind(t.item) == DefKind::Enum;
        let kind = if is_enum { "enum" } else { "struct" };
        let way_out = if t.item.is_local() && !is_enum {
            "Give it a private field, which makes it an object"
        } else {
            "Expose a struct of your own with a private field that holds it"
        };
        Some(format!(
            "all fields of `{}` are public, so Blood gets a plain {kind}, and Rust cannot take one back that \
             owns a text or a list. {way_out}",
            t.name
        ))
    }

    /// Describes a method of `owner` or a free function, or says why it cannot cross.
    fn function(&mut self, item: DefId, owner: Option<&ExposedType>) -> Result<Function, String> {
        let tcx = self.tcx;
        let ident = tcx.opt_item_ident(item).expect("a function has a name");
        if let EvalResult::Deny { feature, is_soft: false, .. } =
            tcx.eval_stability(item, None, DUMMY_SP, None)
        {
            return Err(format!("unstable: it needs the feature `{feature}`"));
        }
        if tcx.generics_of(item).requires_monomorphization(tcx) {
            return Err(match owner {
                Some(_) => "generic: expose it through a free function".into(),
                None => "generic: expose a free function that picks the types".into(),
            });
        }
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate_identity());
        if signature.safety.is_unsafe() || tcx.codegen_fn_attrs(item).safe_target_features {
            return Err("unsafe to call: expose a safe free function around it".into());
        }

        let mut parameters = Vec::new();
        for (i, (ty, ident)) in signature.inputs().iter().zip(tcx.fn_arg_idents(item)).enumerate() {
            let name = ident.map_or(format!("arg{i}"), |ident| ident.name.to_string());
            let refused = |Refusal { ty, why }| format!("`{name}` has the type `{ty}`, which {why}");
            let shape = self.parameter(*ty).map_err(refused)?;
            parameters.push((name, shape));
        }
        let future_gives = self.future_output(item, signature.output());
        let output = future_gives.unwrap_or(signature.output());
        let (ok, error) = match *output.kind() {
            ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Result, adt.did()) => {
                (args.type_at(0), Some(args.type_at(1)))
            }
            _ => (output, None),
        };
        let result = self.result(ok).map_err(|Refusal { ty, why }| format!("the result `{ty}` {why}"))?;
        // The error may be written as `<T as FromStr>::Err`. No lifetime in it matters, because it is copied.
        let env = TypingEnv::non_body_analysis(tcx, item);
        let error = error.map(|e| tcx.try_normalize_erasing_regions(env, e).unwrap_or(e));
        let message_type = error.and_then(|e| self.named_error(e));
        let error = error.map(|e| self.error_type(item, e)).transpose()?;
        let borrows = self.borrowed_parameter(item, signature.inputs(), ok, &result, &parameters)?;
        self.check_implied_lifetimes(item, signature, output)?;

        let (path, name, blood_name) = match owner {
            Some(owner) => (
                format!("{}::{ident}", self.paths[&owner.item]),
                format!("{}__{}", owner.name, ident.name),
                format!("{}::{}", owner.name, ident.name),
            ),
            None => {
                let path = self.paths.get(&item).ok_or(
                    "it cannot be named from the crate root: make its module public or re-export it",
                )?;
                (path.clone(), ident.name.to_string(), ident.name.to_string())
            }
        };
        let block_on = future_gives.map(|_| self.block_on()).transpose()?;
        // Last, because these reserve the names.
        let span = owner.filter(|_| !item.is_local()).map_or(tcx.def_span(item), |owner| owner.span);
        let symbol = self.symbol(&name, blood_name.clone(), span)?;
        let mut function = Function {
            owner: owner.map(|o| o.name.to_string()),
            name: ident.name.to_string(),
            path,
            symbol,
            parameters,
            result,
            error,
            borrows,
            awaited: None,
        };
        if let Some(block_on) = block_on {
            let start = match self.start(item, owner, signature, output, &function) {
                Ok(start) => Some(start),
                Err(reason) => {
                    self.skipped.push(Skipped { item: futures::start_name(&function), reason });
                    None
                }
            };
            function.awaited = Some(Awaited { block_on, start });
        }
        if let Some(Shape::Message { name, .. }) = &function.error {
            self.messages.entry(name.clone()).or_insert((message_type, blood_name));
        }
        Ok(function)
    }

    fn parameter(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let shape = self.shape(ty)?;
        let why = match &shape {
            shape if shape.owns_buffer() => {
                "owns a text or a list, as only a result can: take `&str` or `&[T]` instead"
            }
            Shape::Plain(_) if self.plain(ty).is_none() => {
                "holds an object or a borrow, which only a result can do"
            }
            Shape::Ref { to, .. } if matches!(**to, Shape::Object(_)) => return Ok(shape),
            Shape::Ref { mutable: true, .. } => "would change a copy: only objects can be changed in place",
            Shape::Ref { .. } if self.plain(ty.peel_refs()).is_none() => {
                "holds an object or a borrow, which only a result can do"
            }
            _ => return Ok(shape),
        };
        Err(Refusal { ty, why })
    }

    fn result(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        fn can_return(shape: &Shape) -> bool {
            match shape {
                Shape::Scalar(_) | Shape::Str | Shape::Slice { mutable: false, .. } | Shape::Object(_) => {
                    true
                }
                Shape::String | Shape::Vec(_) => true,
                Shape::Slice { mutable: true, .. } | Shape::Ref { .. } => false,
                Shape::Message { .. } => unreachable!("only an error is one"),
                Shape::Plain(plain) => {
                    plain.variants.iter().flat_map(|v| &v.fields).all(|f| can_return(&f.shape))
                }
            }
        }
        let shape = self.shape(ty)?;
        if can_return(&shape) { Ok(shape) } else { Err(Refusal { ty, why: UNSUPPORTED }) }
    }

    /// The error `ty` of the function `item`: plain data, or else its text.
    fn error_type(&self, item: DefId, ty: Ty<'tcx>) -> Result<Shape, String> {
        let tcx = self.tcx;
        let env = TypingEnv::non_body_analysis(tcx, item);
        let mut unexposed = Vec::new();
        match (self.data(ty, &mut unexposed), unexposed.first()) {
            (None | Some(Shape::String | Shape::Vec(_)), _) => {}
            (Some(data), None) => return Ok(data),
            (Some(_), Some(part)) => {
                let part_path = tcx.def_path_str(part);
                let how = self.how_to_expose(*part);
                return Err(format!("the error `{ty}` is plain data, but `{part_path}` {how}"));
            }
        }

        let named = self.named_error(ty);
        if named.is_some_and(|item| self.exposed(item).is_some()) {
            return Err(format!(
                "the error `{ty}` is an object in Blood, and an error can only be plain data or a text: remove \
                 its mark, and Blood gets its text"
            ));
        }
        let name = named.map_or("Message".into(), |item| tcx.item_name(item).to_string());
        let clash = match self.messages.get(&name) {
            Some((other, function)) if *other != named => Some(format!("the error of `{function}`")),
            _ => self
                .types
                .iter()
                .find(|t| t.name.as_str() == name)
                .map(|t| format!("`{}`", tcx.def_path_str(t.item))),
        };
        if let Some(other) = clash {
            return Err(format!(
                "the error `{ty}` crosses as its text under the name `{name}`, which {other} has already: \
                 rename one, or return another error, such as a `String`"
            ));
        }

        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(env);
        let implements = |name| {
            let item = tcx.get_diagnostic_item(name).expect("a trait of the standard library");
            infcx.type_implements_trait(item, [ty], env).must_apply_modulo_regions()
        };
        let has_display = implements(sym::Display);
        if !has_display && !implements(sym::Debug) {
            return Err(format!(
                "the error `{ty}` is not plain data, and it has no text either: implement `Display` or `Debug`"
            ));
        }
        Ok(Shape::Message { name, has_display })
    }

    /// The type that gives an error its name, if it has one that says something about the error.
    fn named_error(&self, ty: Ty<'tcx>) -> Option<DefId> {
        let adt = ty.ty_adt_def()?;
        let is_wrapper = adt.is_box() || self.is_string(adt) || self.is_vec(adt) || self.is_option(adt);
        (!is_wrapper).then_some(adt.did())
    }

    /// Every lifetime in the type, as often as it stands there. Those that are not written are there, too.
    fn lifetimes(&self, ty: Ty<'tcx>) -> Vec<Region<'tcx>> {
        let mut found = Vec::new();
        self.tcx.for_each_free_region(&ty, |r| found.push(r));
        found
    }

    /// Refuses a signature whose types make one lifetime outlive another: `&'a &'b str` is only a type if `'b`
    /// outlives `'a`, so the function may rely on it. It could then keep what is lent for `'b` in a place for `'a`.
    /// The one such pair that says nothing about two parameters is a `&'a T<'b>` that is a parameter itself.
    fn check_implied_lifetimes(
        &self,
        item: DefId,
        signature: FnSig<'tcx>,
        output: Ty<'tcx>,
    ) -> Result<(), String> {
        let tcx = self.tcx;
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::non_body_analysis(tcx, item));
        // Not the same as the last of them if the function returns a future.
        let types = signature.inputs_and_output.iter().chain([output]);
        let known = OutlivesEnvironment::new(&infcx, CRATE_DEF_ID, env, types.clone());
        let mut all = vec![tcx.lifetimes.re_static];
        all.extend(types.flat_map(|ty| self.lifetimes(ty)));
        // For the message: `'_` says little.
        all.sort_by_key(|r| !r.is_named(tcx));
        let is_parameter = |long: Region<'tcx>, short: Region<'tcx>| {
            signature.inputs().iter().any(|ty| match *ty.kind() {
                ty::Ref(outer, to, _) => outer == short && self.lifetimes(to).contains(&long),
                _ => false,
            })
        };
        for long in all.iter().filter(|r| !r.is_static()) {
            for short in all.iter().filter(|r| *r != long) {
                if known.free_region_map().sub_free_regions(tcx, *short, *long)
                    && !is_parameter(*long, *short)
                {
                    return Err(format!(
                        "its types are only valid if `{long}` outlives `{short}`, which Blood cannot promise"
                    ));
                }
            }
        }
        Ok(())
    }

    /// The one parameter that the result `output` borrows from, if it borrows at all. An error never does: it
    /// is a copy.
    fn borrowed_parameter(
        &self,
        item: DefId,
        inputs: &[Ty<'tcx>],
        output: Ty<'tcx>,
        result: &Shape,
        parameters: &[(String, Shape)],
    ) -> Result<Option<usize>, String> {
        let tcx = self.tcx;
        // `'a: 'b`, `'a: 'static` and trait bounds can turn one lifetime into another, so that the
        // signature alone no longer says what is borrowed.
        let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
        let mut bounded = false;
        tcx.for_each_free_region(&bounds, |_| bounded = true);
        if bounded {
            return Err("it has a bound on a lifetime".into());
        }
        if let Some(i) = inputs.iter().position(|ty| self.lifetimes(*ty).iter().any(|r| r.is_static())) {
            return Err(format!(
                "`{}` is borrowed for `'static`, which Blood cannot promise",
                parameters[i].0
            ));
        }
        let borrowed = self.lifetimes(output);
        if borrowed.iter().any(|r| r.is_static()) {
            return Err("its result is borrowed for `'static`, not from a parameter".into());
        }
        let lent: Vec<_> = inputs.iter().map(|ty| self.lifetimes(*ty)).collect();
        let lenders: Vec<usize> =
            (0..lent.len()).filter(|i| lent[*i].iter().any(|r| borrowed.contains(r))).collect();
        if lenders.len() > 1 {
            return Err("its result may borrow from more than one parameter".into());
        }
        for (i, lifetimes) in lent.iter().enumerate() {
            // Such a function may keep one of its arguments inside another.
            if let Some((j, shared)) = lent[..i]
                .iter()
                .enumerate()
                .find_map(|(j, other)| Some((j, other.iter().find(|r| lifetimes.contains(r))?)))
            {
                return Err(format!(
                    "the lifetime `{shared}` links `{}` and `{}`: give each a lifetime of its own",
                    parameters[j].0, parameters[i].0
                ));
            }
            // And such a one, an argument inside itself.
            if let [outer, inner] = lifetimes[..]
                && outer == inner
            {
                return Err(format!(
                    "the lifetime `{outer}` stands twice in the type of `{}`: leave out the one of the `&`",
                    parameters[i].0
                ));
            }
        }
        let i = match lenders[..] {
            [] if borrowed.is_empty() => return Ok(None),
            [] => return Err("its result borrows from none of its parameters".into()),
            [i] => i,
            _ => unreachable!("checked above"),
        };
        let name = &parameters[i].0;
        let borrows_from_value = matches!(*inputs[i].kind(), ty::Ref(outer, ..) if borrowed.contains(&outer));
        let why = match &parameters[i].1 {
            // Blood sees the `&mut` end with the call, so it would allow a `&self` call while the result
            // is alive. With a `RefCell` inside, that call can free what the result points to.
            Shape::Ref { mutable: true, .. } => {
                "which is `&mut`. Make it a `&self` method, or change the object in one method or free \
                 function and borrow in another"
            }
            // The elements of a `&mut` slice are plain data, which only `&mut` can change. So it may lend, but
            // not to a value that Blood would let others use at the same time.
            Shape::Slice { mutable: true, .. } if borrowed_type(result).is_some() => {
                "which is a `&mut` slice. Take a `&` slice"
            }
            Shape::Ref { to, .. } => match &**to {
                Shape::Object(Object { name: of, drop_symbol: None, .. }) if borrows_from_value => {
                    let or_its_own = if lent[i].len() > 1 {
                        format!(", or return what it borrows itself, with the lifetime `'a` of `{of}<'a>`")
                    } else {
                        String::new()
                    };
                    return Err(format!(
                        "its result borrows from `{name}`, which is `Copy`: Blood may lend a temporary copy. \
                         Return the part by value{or_its_own}"
                    ));
                }
                Shape::Object(object) if !borrows_from_value && object.drop_symbol.is_some() => {
                    return Err(passes_on(name));
                }
                Shape::Plain(_) => "which crosses as a copy",
                _ => return Ok(Some(i)),
            },
            Shape::Object(Object { drop_symbol: Some(_), .. }) => return Err(passes_on(name)),
            _ => return Ok(Some(i)),
        };
        Err(format!("its result borrows from `{name}`, {why}"))
    }

    /// Reports each function whose result borrows from another type than all results of its type before. In Blood,
    /// what a value borrows from is a field, so it has one type.
    fn check_lenders(&self, functions: &[Function]) {
        /// The borrowed type in the result, and what it borrows from as far as `lenders` tells.
        fn borrows<'a>(f: &'a Function, lenders: &Lenders<'a>) -> Option<(&'a str, String)> {
            let made = borrowed_type(&f.result)?;
            let lender = match &f.parameters[f.borrows?].1 {
                Shape::Ref { to, .. } => &**to,
                by_value => by_value,
            };
            let lender = match lender {
                Shape::Object(Object { name, drop_symbol: Some(_), .. }) => name.clone(),
                // It passes on its own.
                Shape::Object(Object { name, .. }) => lenders.get(name.as_str())?.0.clone(),
                Shape::Str => "&str".into(),
                Shape::Slice { element, .. } => match &**element {
                    Shape::Scalar(name) => format!("&[{name}]"),
                    Shape::Plain(Plain { kind: PlainKind::Struct(name), .. }) => format!("&[{name}]"),
                    _ => unreachable!("refused as an element"),
                },
                _ => unreachable!("refused as a lender"),
            };
            Some((made, lender))
        }
        /// By the name of the borrowed type, with the function that says so.
        type Lenders<'a> = HashMap<&'a str, (String, &'a Function)>;

        let mut lenders = Lenders::new();
        loop {
            let known = lenders.len();
            for f in functions {
                if let Some((made, lender)) = borrows(f, &lenders) {
                    lenders.entry(made).or_insert((lender, f));
                }
            }
            if lenders.len() == known {
                break;
            }
        }
        for f in functions {
            let Some((made, lender)) = borrows(f, &lenders) else { continue };
            let (other, first) = &lenders[made];
            if *other != lender {
                let message = format!(
                    "cannot be exposed: the `{made}` in its result borrows from `{lender}`, and the one of `{}` \
                     from `{other}`. In Blood, all values of a type borrow from the same type: return another \
                     one, or leave out one of the two functions",
                    first.blood_name()
                );
                self.error(self.symbols[&f.symbol].1, &f.blood_name(), &message);
            }
        }
    }
}

fn passes_on(name: &str) -> String {
    format!(
        "its result passes on what `{name}` borrows itself, and `{name}` is not `Copy`. Borrow from `{name}`, with \
         the lifetime of a `&` to it"
    )
}

/// The opaque type in a result, by its name in Blood. If the result borrows, that type is what borrows.
fn borrowed_type(result: &Shape) -> Option<&str> {
    match result {
        Shape::Object(object) => Some(&object.name),
        Shape::Plain(Plain { kind: PlainKind::Option, variants }) => {
            borrowed_type(&variants[1].fields[0].shape)
        }
        _ => None,
    }
}

/// The name in Blood of a type that the crate defines.
fn type_name(shape: &Shape) -> Option<String> {
    match shape {
        Shape::Object(Object { name, .. })
        | Shape::Message { name, .. }
        | Shape::Plain(Plain { kind: PlainKind::Struct(name) | PlainKind::Enum(name), .. }) => {
            Some(name.clone())
        }
        _ => None,
    }
}

/// The name of a type that crosses as one word.
fn scalar(ty: Ty<'_>) -> Option<&'static str> {
    match *ty.kind() {
        ty::Bool => Some("bool"),
        ty::Int(int) if int != ty::IntTy::I128 => Some(int.name_str()),
        ty::Uint(uint) if uint != ty::UintTy::U128 => Some(uint.name_str()),
        ty::Float(float @ (ty::FloatTy::F32 | ty::FloatTy::F64)) => Some(float.name_str()),
        _ => None,
    }
}

fn option(some: Shape) -> Shape {
    let variant = |name: &str, fields| Variant {
        name: name.into(),
        path: format!("rt::option::Option::{name}"),
        fields,
    };
    let some = Field { name: "0".into(), ident: "0".into(), shape: some };
    Shape::Plain(Plain {
        kind: PlainKind::Option,
        variants: vec![variant("None", Vec::new()), variant("Some", vec![some])],
    })
}
