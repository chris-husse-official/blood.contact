//! What the consumer crate exposes: finds the marked items, and describes each one or refuses it.
//!
//! The description holds no compiler types, so it outlives the analysis run.

use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LOCAL_CRATE, LocalDefId};
use rustc_hir::{HirId, Node};
use rustc_middle::ty::{self, AdtDef, AssocItem, Ty, TyCtxt, TypingEnv};
use rustc_span::{Symbol, sym};
use std::collections::{HashMap, VecDeque};

pub struct Crate {
    pub name: String,
    pub target: String,
    /// Each is a [`Shape::Plain`] or a [`Shape::Object`].
    pub types: Vec<Shape>,
    pub functions: Vec<Function>,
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
    /// Crosses as words, field by field.
    Plain(Plain),
    /// Stays in storage that Blood owns; its address crosses.
    Object(Object),
    /// `&T`, `&mut T` of a plain value or an object
    Ref { mutable: bool, to: Box<Shape> },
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
    pub path: String,
    pub size: u64,
    pub drop_symbol: String,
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
    /// The parameter that the result borrows from.
    pub borrows: Option<usize>,
}

/// Describes the crate. Everything that cannot cross is reported as a compile error.
pub fn collect(tcx: TyCtxt<'_>) -> Crate {
    check_marks(tcx);
    let marked = |kinds: &[DefKind]| -> Vec<LocalDefId> {
        let items = tcx.hir_crate_items(()).definitions();
        items
            .filter(|d| kinds.contains(&tcx.def_kind(*d)) && is_marked(tcx, d.to_def_id(), "visible"))
            .collect()
    };
    let types = marked(&[DefKind::Struct, DefKind::Enum]);
    let mut collector = Collector {
        tcx,
        prefix: format!("__blood_{}", tcx.crate_name(LOCAL_CRATE)),
        paths: paths_from_root(tcx),
        visible: types.iter().map(|d| d.to_def_id()).collect(),
        symbols: HashMap::new(),
    };
    // In this order because each step relies on what the one before has checked.
    types.iter().for_each(|d| collector.check_type(d.to_def_id()));
    tcx.dcx().abort_if_errors();
    let shapes = types.iter().filter_map(|d| collector.visible_type(d.to_def_id())).collect();
    tcx.dcx().abort_if_errors();
    let mut functions = Vec::new();
    for d in types {
        functions.extend(collector.methods(d.to_def_id()));
    }
    for d in marked(&[DefKind::Fn]) {
        functions.extend(collector.function(d.to_def_id(), None));
    }
    Crate {
        name: tcx.crate_name(LOCAL_CRATE).to_string(),
        target: tcx.sess.opts.target_triple.tuple().to_string(),
        types: shapes,
        functions,
    }
}

fn is_marked(tcx: TyCtxt<'_>, item: DefId, mark: &str) -> bool {
    tcx.get_attrs_by_path(item, &[Symbol::intern("blood"), Symbol::intern(mark)]).next().is_some()
}

/// Whether the method is exposed unless it is skipped.
fn is_exposed_method(tcx: TyCtxt<'_>, method: DefId) -> bool {
    let of_visible_type = |i| {
        let adt = tcx.type_of(i).instantiate_identity().ty_adt_def();
        adt.is_some_and(|adt| is_marked(tcx, adt.did(), "visible"))
    };
    tcx.visibility(method).is_public() && tcx.inherent_impl_of_assoc(method).is_some_and(of_visible_type)
}

/// rustc accepts any `blood::` attribute anywhere. One that would have no effect is an error.
fn check_marks(tcx: TyCtxt<'_>) {
    for owner in tcx.hir_crate_items(()).owners() {
        for (node, attributes) in tcx.hir_attr_map(owner).map.iter() {
            let kind = (node.as_u32() == 0).then(|| tcx.def_kind(owner));
            // The constructor of `struct S(..)` repeats the attributes of `S`.
            if let Node::Ctor(_) = tcx.hir_node(HirId { owner, local_id: *node }) {
                continue;
            }
            for attribute in
                attributes.iter().filter(|a| !a.is_parsed_attr() && a.path()[0].as_str() == "blood")
            {
                let name = attribute.path().iter().map(|s| s.as_str()).collect::<Vec<_>>().join("::");
                let problem = match name.as_str() {
                    "blood::visible" | "blood::skip" if !attribute.is_word() => "takes no arguments",
                    "blood::visible" => match kind {
                        Some(DefKind::Struct | DefKind::Enum | DefKind::Fn) => continue,
                        _ => "belongs on a struct, an enum or a free function",
                    },
                    "blood::skip" => match kind {
                        Some(DefKind::AssocFn) if is_exposed_method(tcx, owner.to_def_id()) => continue,
                        _ => {
                            "does nothing here: it belongs on a public method in an `impl` of a visible type"
                        }
                    },
                    _ => "is not a mark that Blood knows: use `blood::visible` or `blood::skip`",
                };
                tcx.dcx().span_err(attribute.span(), format!("`{name}` {problem}"));
            }
        }
    }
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

/// Why a type cannot cross. Printed only when it is reported: rustc wants short type names in errors only.
struct Refusal<'tcx> {
    ty: Ty<'tcx>,
    why: &'static str,
}

const UNSUPPORTED: &str = "cannot cross to Blood";

struct Collector<'tcx> {
    tcx: TyCtxt<'tcx>,
    /// What every symbol of this crate starts with.
    prefix: String,
    paths: HashMap<DefId, String>,
    visible: Vec<DefId>,
    /// Every symbol so far, with the item it is for.
    symbols: HashMap<String, DefId>,
}

impl<'tcx> Collector<'tcx> {
    fn error(&self, item: DefId, message: &str) {
        let (tcx, path) = (self.tcx, self.tcx.def_path_str(item));
        tcx.dcx().span_err(tcx.def_span(item), format!("`{path}` {message}"));
    }

    fn symbol(&mut self, item: DefId, name: &str) -> String {
        let symbol = format!("{}__{name}", self.prefix);
        if let Some(other) = self.symbols.insert(symbol.clone(), item) {
            let other = self.tcx.def_path_str(other);
            self.error(
                item,
                &format!("and `{other}` would both get the wrapper `{symbol}`: rename or skip one"),
            );
        }
        symbol
    }

    // ---- types

    /// What has to hold before [`Self::plain`] and [`Self::shape`] may look at a visible type.
    fn check_type(&self, item: DefId) {
        let tcx = self.tcx;
        let generics = tcx.generics_of(item);
        if generics.requires_monomorphization(tcx) {
            self.error(item, "is generic: Blood can only see types without parameters");
        } else if !generics.is_empty() {
            self.error(item, "has a lifetime parameter, which cannot cross to Blood yet");
        }
        if !self.paths.contains_key(&item) {
            self.error(item, "cannot be named from the crate root: make its module public or re-export it");
        }
        let name = tcx.item_name(item);
        if let Some(other) =
            self.visible.iter().take_while(|v| **v != item).find(|v| tcx.item_name(**v) == name)
        {
            let other = tcx.def_path_str(*other);
            self.error(item, &format!("has the same name in Blood, `{name}`, as `{other}`: rename one"));
        }
    }

    fn visible_type(&mut self, item: DefId) -> Option<Shape> {
        let (tcx, env) = (self.tcx, TypingEnv::fully_monomorphized());
        let ty = tcx.type_of(item).instantiate_identity();
        if let Some(plain) = self.plain(ty) {
            return Some(plain);
        }
        if !ty.is_sized(tcx, env) {
            self.error(item, "has no fixed size, so Blood cannot store it");
            return None;
        }
        if tcx.type_is_copy_modulo_regions(env, ty) {
            self.error(item, "is `Copy` but not plain data (private or unsupported fields), which cannot cross to Blood yet");
            return None;
        }
        let layout = match tcx.layout_of(env.as_query_input(ty)) {
            Ok(layout) => layout,
            Err(e) => {
                self.error(item, &format!("has no layout: {e}"));
                return None;
            }
        };
        if layout.align.abi.bytes() > 8 {
            let align = layout.align.abi.bytes();
            self.error(item, &format!("is aligned to {align} bytes, and Blood's storage to 8"));
            return None;
        }
        self.symbol(item, &format!("{}__drop", tcx.item_name(item)));
        self.shape(ty).ok()
    }

    /// A type that crosses as words and holds nothing but words. This never looks through a pointer, so
    /// it ends for recursive types too.
    fn plain(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let scalar = |name| Some(Shape::Scalar(name));
        match *ty.kind() {
            ty::Bool => scalar("bool"),
            ty::Int(int) if int != ty::IntTy::I128 => scalar(int.name_str()),
            ty::Uint(uint) if uint != ty::UintTy::U128 => scalar(uint.name_str()),
            ty::Float(float @ (ty::FloatTy::F32 | ty::FloatTy::F64)) => scalar(float.name_str()),
            ty::Tuple(fields) if fields.is_empty() => {
                let unit = Variant { name: String::new(), path: "()".into(), fields: Vec::new() };
                Some(Shape::Plain(Plain { kind: PlainKind::Unit, variants: vec![unit] }))
            }
            ty::Adt(adt, args) if self.is_option(adt) => Some(option(self.plain(args.type_at(0))?)),
            ty::Adt(adt, _) if self.visible.contains(&adt.did()) => self.plain_adt(adt),
            _ => None,
        }
    }

    fn plain_adt(&self, adt: AdtDef<'tcx>) -> Option<Shape> {
        let tcx = self.tcx;
        if adt.has_dtor(tcx) || adt.is_variant_list_non_exhaustive() {
            return None;
        }
        let path = &self.paths[&adt.did()];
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
                let shape = self.plain(tcx.type_of(field.did).instantiate_identity())?;
                fields.push(Field {
                    name: field.name.to_string(),
                    ident: field.ident(tcx).to_string(),
                    shape,
                });
            }
            let path = if adt.is_enum() { format!("{path}::{}", variant.ident(tcx)) } else { path.clone() };
            variants.push(Variant { name: variant.name.to_string(), path, fields });
        }
        let name = tcx.item_name(adt.did()).to_string();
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
                    ty::Slice(element) => {
                        Ok(Shape::Slice { mutable, element: Box::new(self.element(element)?) })
                    }
                    _ => match self.shape(to)? {
                        to @ (Shape::Plain(_) | Shape::Object(_)) => {
                            Ok(Shape::Ref { mutable, to: Box::new(to) })
                        }
                        _ => refuse(UNSUPPORTED),
                    },
                }
            }
            ty::Adt(adt, args) if self.is_option(adt) => Ok(option(self.shape(args.type_at(0))?)),
            ty::Adt(adt, _) if self.visible.contains(&adt.did()) => Ok(Shape::Object(self.object(adt, ty))),
            ty::Adt(adt, _) if adt.did().is_local() => {
                refuse("is not visible to Blood: mark it `#[blood::visible]`")
            }
            _ => refuse(UNSUPPORTED),
        }
    }

    fn is_option(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Option, adt.did())
    }

    fn object(&self, adt: AdtDef<'tcx>, ty: Ty<'tcx>) -> Object {
        let name = self.tcx.item_name(adt.did()).to_string();
        let layout = self.tcx.layout_of(TypingEnv::fully_monomorphized().as_query_input(ty));
        let size = layout.expect("`visible_type` has computed it").size.bytes();
        let drop_symbol = format!("{}__{name}__drop", self.prefix);
        Object { name, path: self.paths[&adt.did()].clone(), size, drop_symbol }
    }

    /// The element of a slice, which both languages read in place.
    fn element(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let why = match self.plain(ty) {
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

    fn methods(&mut self, item: DefId) -> Vec<Function> {
        let tcx = self.tcx;
        let items =
            tcx.inherent_impls(item).iter().flat_map(|i| tcx.associated_items(*i).in_definition_order());
        let public = |f: &&AssocItem| f.is_fn() && tcx.visibility(f.def_id).is_public();
        let exposed = items.filter(public).filter(|f| !is_marked(tcx, f.def_id, "skip"));
        exposed.filter_map(|f| self.function(f.def_id, Some(item))).collect()
    }

    fn function(&mut self, item: DefId, owner: Option<DefId>) -> Option<Function> {
        let tcx = self.tcx;
        let ident = tcx.opt_item_ident(item).expect("a function has a name");
        let (path, name) = match owner {
            Some(owner) => (
                format!("{}::{ident}", self.paths[&owner]),
                format!("{}__{}", tcx.item_name(owner), ident.name),
            ),
            None => match self.paths.get(&item) {
                Some(path) => (path.clone(), ident.name.to_string()),
                None => {
                    self.error(
                        item,
                        "cannot be named from the crate root: make its module public or re-export it",
                    );
                    return None;
                }
            },
        };
        let symbol = self.symbol(item, &name);
        if tcx.generics_of(item).requires_monomorphization(tcx) {
            self.error(item, "is generic: skip it, and expose the instance you need through a free function");
            return None;
        }
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate_identity());
        if signature.safety.is_unsafe() || tcx.codegen_fn_attrs(item).safe_target_features {
            self.error(item, "is unsafe to call: skip it, and expose a safe function around it");
            return None;
        }

        let refused = |this: &Self, Refusal { ty, why }: Refusal<'tcx>, place: &str| {
            let or_skip = if owner.is_some() { ", or skip the method" } else { "" };
            this.error(
                item,
                &format!("cannot be exposed: {place} `{ty}` {why}. Change the signature{or_skip}"),
            );
        };
        let mut parameters = Vec::new();
        for (i, (ty, ident)) in signature.inputs().iter().zip(tcx.fn_arg_idents(item)).enumerate() {
            let name = ident.map_or(format!("arg{i}"), |ident| ident.name.to_string());
            match self.parameter(*ty) {
                Ok(shape) => parameters.push((name, shape)),
                Err(refusal) => {
                    refused(self, refusal, &format!("the type of `{name}`,"));
                    return None;
                }
            }
        }
        let (ok, error) = match *signature.output().kind() {
            ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Result, adt.did()) => {
                (args.type_at(0), Some(args.type_at(1)))
            }
            _ => (signature.output(), None),
        };
        let shapes = self.result(ok).map_err(|r| (r, "the result")).and_then(|result| {
            let error = error.map(|e| self.error_type(e)).transpose().map_err(|r| (r, "the error"))?;
            Ok((result, error))
        });
        let (result, error) = match shapes {
            Ok(shapes) => shapes,
            Err((refusal, place)) => {
                refused(self, refusal, place);
                return None;
            }
        };
        let borrows = match self.borrowed_parameter(item, signature, &parameters) {
            Ok(borrows) => borrows,
            Err(why) => {
                self.error(item, &why);
                return None;
            }
        };
        let owner = owner.map(|o| tcx.item_name(o).to_string());
        Some(Function {
            owner,
            name: ident.name.to_string(),
            path,
            symbol,
            parameters,
            result,
            error,
            borrows,
        })
    }

    fn parameter(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let shape = self.shape(ty)?;
        let why = match &shape {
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
                Shape::Slice { mutable: true, .. } | Shape::Ref { .. } => false,
                Shape::Plain(plain) => {
                    plain.variants.iter().flat_map(|v| &v.fields).all(|f| can_return(&f.shape))
                }
            }
        }
        let shape = self.shape(ty)?;
        if can_return(&shape) { Ok(shape) } else { Err(Refusal { ty, why: UNSUPPORTED }) }
    }

    fn error_type(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        self.shape(ty)?;
        self.plain(ty)
            .ok_or(Refusal { ty, why: "is not plain data, and a Blood error can hold nothing else yet" })
    }

    /// The one parameter that the result borrows from, if it borrows at all.
    fn borrowed_parameter(
        &self,
        item: DefId,
        signature: ty::FnSig<'tcx>,
        parameters: &[(String, Shape)],
    ) -> Result<Option<usize>, String> {
        let tcx = self.tcx;
        let lifetimes = |ty: Ty<'tcx>| {
            let mut found = Vec::new();
            tcx.for_each_free_region(&ty, |r| found.push(r));
            found
        };
        // `'a: 'b`, `'a: 'static` and trait bounds can turn one lifetime into another, so that the
        // signature alone no longer says what is borrowed.
        let bounds = tcx.predicates_of(item).instantiate_identity(tcx).predicates;
        let mut bounded = false;
        tcx.for_each_free_region(&bounds, |_| bounded = true);
        if bounded {
            return Err("cannot be exposed: it has a bound on a lifetime".into());
        }
        if let Some(i) = signature.inputs().iter().position(|ty| lifetimes(*ty).iter().any(|r| r.is_static()))
        {
            return Err(format!(
                "cannot be exposed: `{}` is borrowed for `'static`, which Blood cannot promise",
                parameters[i].0
            ));
        }
        let borrowed = lifetimes(signature.output());
        if borrowed.iter().any(|r| r.is_static()) {
            return Err(
                "cannot be exposed: its result is borrowed for `'static`, not from a parameter".into()
            );
        }
        let lenders: Vec<usize> = (0..parameters.len())
            .filter(|i| lifetimes(signature.inputs()[*i]).iter().any(|r| borrowed.contains(r)))
            .collect();
        match lenders[..] {
            [] if borrowed.is_empty() => Ok(None),
            [] => Err("cannot be exposed: its result borrows from none of its parameters".into()),
            [i] => match &parameters[i] {
                (name, Shape::Ref { to, .. }) if matches!(**to, Shape::Plain(_)) => Err(format!(
                    "cannot be exposed: its result borrows from `{name}`, which crosses as a copy"
                )),
                // Blood sees the `&mut` end with the call, so it would allow a `&self` call while the result
                // is alive. With a `RefCell` inside, that call can free what the result points to. A
                // `&mut` slice may lend: its elements are plain data, which only `&mut` can change.
                (name, Shape::Ref { mutable: true, .. }) => Err(format!(
                    "cannot be exposed: its result borrows from `{name}`, which is `&mut`. Make it a `&self` \
                     method, or change the object in one method or free function and borrow in another"
                )),
                _ => Ok(Some(i)),
            },
            _ => Err("cannot be exposed: its result may borrow from more than one parameter".into()),
        }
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
