//! Names for what a function gives that has none: the box for an `impl Iterator<Item = &K>`, or an iterator of the standard
//! library, as `Rev<Iter<'a, K>>`.
//!
//! Such a type needs what every object needs, a `pub type` with a mark. So the driver writes one into the crate, in a module
//! of its own, and describes the crate again with it. From there on nothing is special about the type but its name in Blood:
//! that is inside of the type with the method, or of the service, where the crate can have none, as `Graph.GivenWeights`.
//! Functions that give the same type share it, and it is called after the first one.
//!
//! Which types these are, [`crate::subset`] finds out: see `unnamed.rs` there.
//!
//! The module also has what leads to a trait object: a struct around each `&dyn Trait` that a function takes, and functions that
//! make one, or a `Box<dyn Trait>`, of a value of each type with the trait. See [`crate::kinds::object::dynamic`].
//! And a struct around each `&mut` of data that a function gives.

use crate::erased;
use crate::kinds::own_trait;
use crate::subset::{Collector, callable, name_here, path_in};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, GenericArgsRef, Region, Ty, TyCtxt};
use rustc_span::{Symbol, sym};

const MODULE: &str = "__blood_given";

/// A type that gets a name.
#[derive(Clone)]
pub struct Given {
    /// In Blood.
    pub name: String,
    /// Its parameters, and how the module writes it. In there a type parameter is its number, so that what differs in their
    /// names alone is the same.
    parameters: String,
    of: String,
    types: Vec<String>,
    /// How many lifetimes it has, and how many bounds. A type with more of them can be given by more functions.
    counts: (usize, usize),
}

impl Given {
    /// The item in the module.
    fn source(&self) -> String {
        let Given { name, parameters, of, .. } = self;
        // No name of Rust's has a dot.
        let item = name.replace('.', "__0");
        let mut text = format!("{parameters} = {of}");
        for (n, name) in self.types.iter().enumerate() {
            text = text.replace(&numbered(n), name);
        }
        format!("    #[blood::expose(given = \"{name}\")]\n    pub type {item}{text};\n")
    }

    /// The same without its lifetimes: Blood has one type for all that differ in these alone.
    fn form(&self) -> String {
        let mut parts = self.of.split('\'');
        let first = parts.next().unwrap_or_default().to_string();
        parts.fold(first, |all, part| {
            let own = part.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
            // One of a `for<'b0>` is a part of the type.
            all + if part.starts_with('b') { part } else { own }
        })
    }
}

/// Everything in the module.
#[derive(Clone, Default)]
pub struct Added {
    pub types: Vec<Given>,
    pub objects: Vec<Dynamic>,
}

impl Added {
    pub fn is_empty(&self) -> bool {
        self.types.is_empty() && self.objects.is_empty()
    }

    pub fn has(&self, name: &str) -> bool {
        self.types.iter().any(|some| some.name == name) || self.objects.iter().any(|some| some.name == name)
    }
}

/// A trait object, and the ways into it.
#[derive(Clone)]
pub struct Dynamic {
    /// In Blood.
    pub name: String,
    pub of: Object,
    /// The functions in the `impl`.
    pub ways: String,
    /// What these need besides.
    pub items: String,
}

#[derive(Clone, PartialEq)]
pub enum Object {
    /// The struct that the driver writes around a borrow.
    Lent(Lent),
    /// A `pub type` for a box, by its path, the number of its lifetimes, and its type parameters.
    Owned { path: String, lifetimes: usize, types: Vec<String> },
}

/// What the struct around a borrow has in it.
#[derive(Clone, Copy, PartialEq)]
pub enum Around {
    Ref,
    Mut,
    /// A list of them, which Blood fills: it has no list of borrows itself.
    List { is_mut: bool },
    /// Data behind a `&mut`: see [`crate::kinds::place::lent`].
    Place { has_with: bool },
}

/// `&'a0 (dyn Trait + 'a0)`, or the same with a `&mut`. What the `dyn` holds can have another lifetime, `'a1` or `'static`.
#[derive(Clone, PartialEq)]
pub struct Lent {
    pub around: Around,
    /// Whether the trait itself says that nothing borrowed has it.
    pub is_always_static: bool,
    /// The `dyn`.
    pub of: String,
}

/// What the name of a trait with the ways starts with. The rest is the name of the type.
const WAYS: &str = "Ways__0";

impl Dynamic {
    fn source(&self) -> String {
        let Dynamic { name, of, ways, items } = self;
        // No name of Rust's has a dot.
        let item = name.replace('.', "__0");
        match of {
            Object::Lent(Lent { around, is_always_static, of }) => {
                let (copied, held) = match around {
                    Around::Ref => ("#[derive(Clone, Copy)] ", format!("&'a0 ({of})")),
                    Around::Mut | Around::Place { .. } => ("", format!("&'a0 mut ({of})")),
                    Around::List { is_mut } => ("", format!("rt::vec::Vec<&'a0 {}({of})>", if *is_mut { "mut " } else { "" })),
                };
                let own = match around {
                    Around::List { is_mut: false } => list_of(of),
                    Around::List { is_mut: true } => list_to_change(*is_always_static, of),
                    Around::Place { has_with } => place_of(*has_with, of),
                    Around::Mut | Around::Ref => lends(*around, *is_always_static, of),
                };
                let lifetimes = if of.contains("'a1") { "<'a0, 'a1>" } else { "<'a0>" };
                format!(
                    "    #[blood::visible] {copied}pub struct {item}{lifetimes}(pub(crate) {held});\n\
                     \x20   impl{lifetimes} {item}{lifetimes} {{\n{ways}{own}    }}\n"
                )
            }
            Object::Owned { path, lifetimes, types } => {
                let all = |more: &str| {
                    let types = types.iter().map(|ty| format!("{ty}{more}"));
                    let all: Vec<_> = vec!["'a1".to_string(); *lifetimes].into_iter().chain(types).collect();
                    if all.is_empty() { String::new() } else { format!("<{}>", all.join(", ")) }
                };
                let (lifetimes, own) = (all(""), all(": 'static"));
                // Each has its declaration in the trait, as the wrappers call it by that.
                let declared: String = ways.lines().filter_map(|way| Some(format!("{};\n", way.split_once(" {")?.0))).collect();
                format!(
                    "    pub trait {WAYS}{item}{own} {{\n{declared}    }}\n\
                     \x20   impl{own} {WAYS}{item}{lifetimes} for {path}{lifetimes} {{\n{ways}    }}\n{items}"
                )
            }
        }
    }
}

/// What makes another one of it, for a shorter time. A `&mut` is gone when a function has it, and one that holds something for ever
/// is not the type of one that need not.
fn lends(around: Around, is_always_static: bool, of: &str) -> String {
    let (says, held) = of.rsplit_once(" + ").expect("the lifetime of what it holds is the last that it says");
    let short = if is_always_static { "'static" } else { "'b" };
    match around {
        Around::Ref if held == "'static" && !is_always_static => format!("        pub fn lend(self) -> &'a0 ({says} + 'a0) {{ self.0 }}\n"),
        Around::Mut => format!(
            "        pub fn lend<'b>(&'b self) -> &'b ({says} + {short}) {{ &*self.0 }}
        pub fn lend_mut<'b>(&'b mut self) -> &'b mut ({says} + {short}) {{ &mut *self.0 }}\n"
        ),
        Around::Ref | Around::List { .. } | Around::Place { .. } => String::new(),
    }
}

/// The functions of a `&'a0 mut of`, where `of` is data. One that changes it has the borrow for good.
fn place_of(has_with: bool, of: &str) -> String {
    let with = format!("        pub fn with(self, change: impl FnOnce(&mut ({of}))) {{ change(self.0) }}\n");
    format!(
        "        pub fn get(&self) -> &({of}) {{ self.0 }}
        pub fn set(self, value: {of}) {{ *self.0 = value }}
        pub fn replace(self, value: {of}) -> {of} {{ rt::mem::replace(self.0, value) }}\n{}",
        if has_with { &with } else { "" }
    )
}

/// The functions of a list of `&'a0 of`.
fn list_of(of: &str) -> String {
    format!(
        "        pub fn new() -> Self {{ Self(rt::vec::Vec::new()) }}
        pub fn push(&mut self, of: &'a0 ({of})) {{ self.0.push(of) }}
        pub fn len(&self) -> usize {{ self.0.len() }}
        pub fn get(&self, at: usize) -> rt::option::Option<&'a0 ({of})> {{ self.0.get(at).copied() }}\n"
    )
}

/// The functions of a list of `&'a0 mut of`, which lends each for as long as it is lent itself.
fn list_to_change(is_always_static: bool, of: &str) -> String {
    let (says, _) = of.rsplit_once(" + ").expect("the lifetime of what it holds is the last that it says");
    let short = if is_always_static { "'static" } else { "'b" };
    format!(
        "        pub fn new() -> Self {{ Self(rt::vec::Vec::new()) }}
        pub fn push(&mut self, of: &'a0 mut ({of})) {{ self.0.push(of) }}
        pub fn len(&self) -> usize {{ self.0.len() }}
        pub fn get<'b>(&'b self, at: usize) -> rt::option::Option<&'b ({says} + {short})> {{ self.0.get(at).map(|of| &**of as &'b ({says} + {short})) }}
        pub fn get_mut<'b>(&'b mut self, at: usize) -> rt::option::Option<&'b mut ({says} + {short})> {{ self.0.get_mut(at).map(|of| &mut **of as &'b mut ({says} + {short})) }}\n"
    )
}

/// The name in Blood of a struct in the module.
pub fn name_of(item: Symbol) -> Symbol {
    Symbol::intern(&item.as_str().replace("__0", "."))
}

/// The name of the type whose ways the trait has, if it is one in the module.
pub fn ways_of(tcx: TyCtxt<'_>, item: DefId) -> Option<Symbol> {
    let name = tcx.item_name(item);
    let of = name.as_str().strip_prefix(WAYS).filter(|_| is_given(tcx, item))?;
    Some(name_of(Symbol::intern(of)))
}

/// Whether the function makes a trait object.
pub fn is_way(tcx: TyCtxt<'_>, function: DefId) -> bool {
    tcx.trait_of_assoc(function).is_some_and(|of| ways_of(tcx, of).is_some())
}

/// Adds `new` to `all`, or to the one for the same type what that has not. Says whether anything is new.
pub fn add(all: &mut Vec<Given>, new: Given) -> bool {
    let Some(old) = all.iter_mut().find(|old| old.form() == new.form()) else {
        all.push(new);
        return true;
    };
    let is_more = new.counts > old.counts;
    if is_more {
        *old = Given { name: std::mem::take(&mut old.name), ..new };
    }
    is_more
}

/// The same, unless it is a need that the module has no bound for.
pub fn bound_for(need: &str) -> Option<&'static str> {
    let path = path_of_bound(need);
    (need == erased::BROUGHT || path != path_of_bound(erased::BROUGHT)).then_some(path)
}

/// The trait in the module that says the same as the need.
fn path_of_bound(need: &str) -> &'static str {
    match need {
        "copy" => "rt::marker::Copy",
        "eq" => "rt::cmp::PartialEq",
        "ord" => "rt::cmp::Ord",
        "partial_ord" => "rt::cmp::PartialOrd",
        "hash" => "rt::hash::Hash",
        "show" => "rt::fmt::Display",
        "default" => "rt::default::Default",
        _ => "rt::clone::Clone",
    }
}

/// What stands for the type parameter number `n` of a [`Given`]. No type is written like this.
fn numbered(n: usize) -> String {
    format!("<{n}>")
}

/// The module with these types, and nothing if there are none.
pub fn module(all: &Added) -> String {
    if all.is_empty() {
        return String::new();
    }
    let items: String = all.types.iter().map(Given::source).chain(all.objects.iter().map(Dynamic::source)).collect();
    format!("/// Added for Blood\nmod {MODULE} {{\n    extern crate std as rt;\n{items}}}\n")
}

/// Whether the item is one of the module.
pub fn is_given(tcx: TyCtxt<'_>, item: DefId) -> bool {
    let module = tcx.opt_parent(item);
    module.is_some_and(|module| {
        module.is_local() && tcx.opt_item_name(module).is_some_and(|name| name.as_str() == MODULE)
    })
}

/// The name for what the function `name` gives, inside of the type `owner` or of the service, unless `is_taken`.
pub fn name_for(owner: Option<Symbol>, name: Symbol, is_taken: impl Fn(&str) -> bool) -> String {
    let inside = match owner {
        None => "Rust.Given".to_string(),
        // Of a type that has such a name itself, what it gives is beside it.
        Some(owner) if owner.as_str().contains('.') => owner.to_string(),
        Some(owner) => format!("{owner}.Given"),
    };
    let name = name.as_str().split('_').fold(inside, |mut all, part| {
        let mut letters = part.chars();
        all.extend(letters.next().into_iter().flat_map(char::to_uppercase).chain(letters));
        all
    });
    let numbered = (2..).map(|n| format!("{name}{n}"));
    [name.clone()].into_iter().chain(numbered).find(|name| !is_taken(name)).expect("there is no end of them")
}

/// Writes types as Rust's source, for the module. The lifetimes are `'a0` and on, and the type parameters have the names of
/// `scope`.
pub struct Writer<'a, 'tcx> {
    collector: &'a Collector<'a, 'tcx>,
    lifetimes: Vec<Region<'tcx>>,
    scope: &'a [Symbol],
    /// The parameters in the type, in the order in which they are there, each with whether its values are `Copy`.
    used: Vec<(usize, bool)>,
}

impl<'a, 'tcx> Writer<'a, 'tcx> {
    pub fn new(
        collector: &'a Collector<'a, 'tcx>,
        lifetimes: Vec<Region<'tcx>>,
        scope: &'a [Symbol],
    ) -> Self {
        Writer { collector, lifetimes, scope, used: Vec::new() }
    }

    /// The same for a trait with its arguments.
    pub fn trait_(mut self, item: DefId, args: GenericArgsRef<'tcx>) -> Option<String> {
        let args = self.collector.tcx.mk_args(&args[1..]);
        let args = self.arguments(args, &[])?;
        Some(format!("{}{}", self.path(item)?, self.with_names(args)))
    }

    /// How the module writes the type.
    pub fn source(mut self, ty: Ty<'tcx>) -> Option<String> {
        let source = self.ty(ty)?;
        Some(self.with_names(source))
    }

    /// The text with the names of the type parameters in it.
    fn with_names(&self, source: String) -> String {
        let used = self.used.iter().enumerate();
        used.fold(source, |text, (n, (p, _))| text.replace(&numbered(n), self.scope[*p].as_str()))
    }

    /// `ty`, called `name` in Blood, whose values have what `needs` says. `None`: something in it cannot be named from here.
    pub fn item(mut self, ty: Ty<'tcx>, name: String, mut needs: erased::Needs) -> Option<Given> {
        let of = self.ty(ty)?;
        let lifetimes = (0..self.lifetimes.len()).map(|n| format!("'a{n}"));
        needs.extend(self.needs(ty)?);
        needs.retain(|(p, need)| ![erased::OWN_IMPL, erased::GIVEN].contains(need) && self.used.iter().any(|(own, _)| own == p));
        let types = self.used.iter().enumerate().map(|(n, (p, is_copy))| {
            let asked = needs.iter().filter(|(of, _)| of == p).map(|(_, need)| self.bound(need));
            let bounds = is_copy.then(|| Some("rt::marker::Copy".to_string())).into_iter().chain(asked).collect::<Option<Vec<_>>>()?;
            Some(if bounds.is_empty() { numbered(n) } else { format!("{}: {}", numbered(n), bounds.join(" + ")) })
        });
        let types = types.collect::<Option<Vec<_>>>()?;
        let parameters: Vec<_> = lifetimes.chain(types).collect();
        let parameters =
            if parameters.is_empty() { String::new() } else { format!("<{}>", parameters.join(", ")) };
        let types = self.used.iter().map(|(p, _)| self.scope[*p].to_string()).collect();
        let counts = (self.lifetimes.len(), needs.len());
        Some(Given { name, parameters, of, types, counts })
    }

    /// The bound that says the same as the need, also if it is for a trait of the crate. `None` if that has a parameter that is not
    /// one of the type.
    fn bound(&self, need: &str) -> Option<String> {
        let Some((name, of)) = own_trait::need::parts(need) else { return Some(path_of_bound(need).into()) };
        let own = own_trait::take::all(self.collector.tcx).iter().find(|own| own.name == name)?;
        let of = of.into_iter().map(|p| self.used.iter().position(|(own, _)| *own == p).map(numbered)).collect::<Option<Vec<_>>>()?;
        let angled = if of.is_empty() { String::new() } else { format!("<{}>", of.join(", ")) };
        Some(format!("{}{angled}", self.path(own.item)?))
    }

    /// What an iterator of the standard library needs to be one: `Difference<'a, T>` compares its values. What a box needs,
    /// it has with it.
    fn needs(&self, ty: Ty<'tcx>) -> Option<erased::Needs> {
        let tcx = self.collector.tcx;
        let is_iterator = tcx
            .get_diagnostic_item(sym::Iterator)
            .filter(|_| ty.ty_adt_def().is_some_and(|adt| !adt.is_box()));
        let Some(iterator) = is_iterator else { return Some(Default::default()) };
        let bound = ty::Upcast::upcast(ty::TraitRef::new(tcx, iterator, [ty]), tcx);
        let needs = erased::needs(tcx, &[bound]).ok()?;
        needs.iter().all(|(_, need)| !["write", "read"].contains(need)).then_some(needs)
    }

    fn lifetime(&self, lifetime: Region<'tcx>) -> Option<String> {
        if lifetime.is_static() {
            return Some("'static".into());
        }
        if let ty::ReBound(ty::BoundVarIndexKind::Bound(depth), bound) = lifetime.kind() {
            return Some(format!("'b{}", bound.var.as_usize())).filter(|_| depth == ty::INNERMOST);
        }
        self.lifetimes.iter().position(|own| *own == lifetime).map(|n| format!("'a{n}"))
    }

    fn all(&mut self, types: impl IntoIterator<Item = Ty<'tcx>>) -> Option<Vec<String>> {
        types.into_iter().map(|ty| self.ty(ty)).collect()
    }

    fn ty(&mut self, ty: Ty<'tcx>) -> Option<String> {
        let tcx = self.collector.tcx;
        if let Some(p) = erased::parameter(tcx, ty) {
            self.scope.get(p)?;
            let known = self.used.iter().position(|(own, _)| *own == p);
            return Some(numbered(known.unwrap_or_else(|| {
                self.used.push((p, erased::is_bits(tcx, ty)));
                self.used.len() - 1
            })));
        }
        Some(match *ty.kind() {
            ty::Str => "str".into(),
            _ if ty.is_primitive() => ty.to_string(),
            ty::Never => "!".into(),
            ty::Ref(lifetime, to, mutability) => {
                format!(
                    "&{} {}{}",
                    self.lifetime(lifetime)?,
                    if mutability.is_mut() { "mut " } else { "" },
                    self.part(to)?
                )
            }
            ty::Slice(of) => format!("[{}]", self.ty(of)?),
            ty::Array(of, len) => format!("[{}; {}]", self.ty(of)?, len.try_to_target_usize(tcx)?),
            ty::Tuple(parts) => {
                format!("({})", self.all(parts)?.into_iter().map(|part| part + ",").collect::<String>())
            }
            ty::Adt(adt, args) => format!("{}{}", self.path(adt.did())?, self.arguments(args, &[])?),
            ty::Dynamic(bounds, lifetime) => self.object(bounds, lifetime)?,
            ty::FnPtr(..) => {
                let signature = ty.fn_sig(tcx);
                if signature.safety().is_unsafe()
                    || signature.abi() != rustc_abi::ExternAbi::Rust
                    || signature.c_variadic()
                {
                    return None;
                }
                let of = signature.skip_binder();
                let gets = self.all(of.inputs().iter().copied())?.join(", ");
                format!("{}fn({gets}) -> {}", for_all(signature.bound_vars()), self.ty(of.output())?)
            }
            _ => return None,
        })
    }

    /// The same behind a `&`, where a `dyn A + B` needs parentheses.
    fn part(&mut self, ty: Ty<'tcx>) -> Option<String> {
        let of = self.ty(ty)?;
        Some(if ty.is_trait() { format!("({of})") } else { of })
    }

    fn arguments(&mut self, args: GenericArgsRef<'tcx>, more: &[String]) -> Option<String> {
        let tcx = self.collector.tcx;
        let mut all = Vec::new();
        for arg in args.iter() {
            all.push(match arg.kind() {
                ty::GenericArgKind::Lifetime(lifetime) => self.lifetime(lifetime)?,
                ty::GenericArgKind::Type(ty) if self.collector.has_global_allocator(ty) => continue,
                ty::GenericArgKind::Type(ty) => self.ty(ty)?,
                ty::GenericArgKind::Const(value) => constant(tcx, value)?,
            });
        }
        all.extend_from_slice(more);
        Some(if all.is_empty() { String::new() } else { format!("<{}>", all.join(", ")) })
    }

    /// The path of a type or a trait, if the module can use it.
    fn path(&self, item: DefId) -> Option<String> {
        let tcx = self.collector.tcx;
        if let Some(path) = self.collector.paths.get(&item) {
            return Some(path.clone());
        }
        // Of another crate, there is one that leads to it from outside.
        if item.is_local()
            || callable::check_stable(tcx, item).is_err()
            || !tcx.visible_parent_map(()).contains_key(&item)
        {
            return None;
        }
        let (krate, rest) = path_in(tcx, item);
        Some(format!("::{}::{rest}", name_here(tcx, &krate)?))
    }

    fn object(
        &mut self,
        bounds: &'tcx ty::List<ty::PolyExistentialPredicate<'tcx>>,
        lifetime: Region<'tcx>,
    ) -> Option<String> {
        let tcx = self.collector.tcx;
        let principal = bounds.principal()?;
        let gives: Vec<_> = bounds.projection_bounds().collect();
        let mut all = vec![match tcx.fn_trait_kind_from_def_id(principal.def_id()) {
            Some(kind) => {
                // One list of lifetimes for both.
                let gives = gives.first()?;
                let whole = principal.map_bound(|of| of.args.type_at(0));
                let ty::Tuple(gets) = *whole.skip_binder().kind() else { return None };
                let gives = gives.skip_binder().term.as_type()?;
                let gets = self.all(gets)?.join(", ");
                let name = match kind {
                    ty::ClosureKind::Fn => "Fn",
                    ty::ClosureKind::FnMut => "FnMut",
                    ty::ClosureKind::FnOnce => "FnOnce",
                };
                format!("{}rt::ops::{name}({gets}) -> {}", for_all(whole.bound_vars()), self.ty(gives)?)
            }
            None => {
                let of = principal.no_bound_vars()?;
                let mut named = Vec::new();
                for one in gives {
                    let one = one.no_bound_vars()?;
                    named.push(format!("{} = {}", tcx.item_name(one.def_id), self.ty(one.term.as_type()?)?));
                }
                format!("{}{}", self.path(of.def_id)?, self.arguments(of.args, &named)?)
            }
        }];
        for auto in bounds.auto_traits() {
            all.push(self.path(auto)?);
        }
        all.push(self.lifetime(lifetime)?);
        Some(format!("dyn {}", all.join(" + ")))
    }
}

fn constant<'tcx>(tcx: TyCtxt<'tcx>, value: ty::Const<'tcx>) -> Option<String> {
    let of = value.try_to_value()?;
    if of.ty.is_bool() {
        return of.try_to_bool().map(|is| is.to_string());
    }
    (of.ty == tcx.types.usize).then(|| value.try_to_target_usize(tcx)).flatten().map(|n| n.to_string())
}

fn for_all(bound: &ty::List<ty::BoundVariableKind<'_>>) -> String {
    if bound.is_empty() {
        return String::new();
    }
    let names: Vec<_> = (0..bound.len()).map(|n| format!("'b{n}")).collect();
    format!("for<{}> ", names.join(", "))
}
